//! Whether there is a new Erle, and whether a download is it: docs/updates.md, and what is
//! promised is in `spec/Update.tla`. Nothing here fetches or installs. The phone has the same in
//! `Release.kt`, and both are tried on `crates/core/tests/cases/updates.json`.

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use ring::signature::{UnparsedPublicKey, ECDSA_P256_SHA256_ASN1};
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::Path;

/// The key for tests. Anybody may have its other half, so a release that has it does not update.
const TEST: &str = "MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEA0o+wADg3h+K2mNGxIxKdDTsMCypar0XnKQhy/n0kZE2Jv632sLkMZgRZkeZ7Hsd1+tuA4N/msRxwMxFQrICCw==";

/// The public half of the key that signs releases, as `openssl pkey -pubout` writes it, on one
/// line. The same is in `Release.kt`.
const KEY: &str = "MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEbDal9LupfSet1F/bfD5xt+Pm5lO1aDFuRQ8yyjfMDFhiYBWdromLLFc2bd9/krnwWVj9NA+QG7vX39B+Oqu1bA==";

/// What a release has for this system.
#[derive(Debug, Clone, PartialEq)]
pub struct New {
    pub version: String,
    pub size: u64,
    pub sum: String,
}

/// The key to check with, or none where nothing may be updated.
pub fn key() -> Option<&'static str> {
    trusted(KEY, cfg!(debug_assertions))
}

fn trusted(key: &str, debug: bool) -> Option<&str> {
    (key != TEST || debug).then_some(key)
}

/// The three numbers of a version. Nothing else is one.
fn numbers(version: &str) -> Option<[u16; 3]> {
    let number = |part: &str| {
        let plain = part.len() <= 4 && part.bytes().all(|b| b.is_ascii_digit());
        part.parse().ok().filter(|_| plain)
    };
    let parts: Option<Vec<u16>> = version.split('.').map(number).collect();
    parts?.try_into().ok()
}

/// What `list` has under the name `file`, if `key` signed it and it is higher than the version
/// that is `here`. Nothing in it is read before the signature is right.
pub fn newer(list: &[u8], sig: &[u8], file: &str, here: &str, key: &str) -> Option<New> {
    // What stands before the point says only what kind of key it is.
    let key = BASE64.decode(key).ok()?;
    let point = &key[key.len().checked_sub(65)?..];
    UnparsedPublicKey::new(&ECDSA_P256_SHA256_ASN1, point).verify(list, sig).ok()?;

    let list: serde_json::Value = serde_json::from_slice(list).ok()?;
    let version = list["version"].as_str()?;
    if numbers(version)? <= numbers(here)? {
        return None;
    }
    let (size, sum) = (list["files"][file]["size"].as_u64()?, list["files"][file]["sha256"].as_str()?);
    let whole = size > 0 && sum.len() == 64 && sum.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    whole.then(|| New { version: version.into(), size, sum: sum.into() })
}

impl New {
    /// Whether this download is the very file of the list.
    pub fn is(&self, download: &Path) -> std::io::Result<bool> {
        let mut file = std::fs::File::open(download)?;
        if file.metadata()?.len() != self.size {
            return Ok(false);
        }
        let (mut sum, mut some) = (Sha256::new(), [0; 1 << 16]);
        loop {
            match file.read(&mut some)? {
                0 => break,
                n => sum.update(&some[..n]),
            }
        }
        Ok(sum.finalize().iter().map(|b| format!("{b:02x}")).collect::<String>() == self.sum)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cases_the_phone_is_tried_on_too() {
        let cases: Vec<serde_json::Value> = serde_json::from_str(include_str!("../../core/tests/cases/updates.json")).unwrap();
        for case in &cases {
            let words = |key: &str| case[key].as_str().unwrap();
            let sig = BASE64.decode(words("sig")).unwrap();
            let new = newer(words("list").as_bytes(), &sig, words("file"), words("here"), TEST);
            let wanted = case["new"].as_object().map(|new| New {
                version: new["version"].as_str().unwrap().into(),
                size: new["size"].as_u64().unwrap(),
                sum: new["sha256"].as_str().unwrap().into(),
            });
            assert_eq!(new, wanted, "{}", words("why"));
            if let Some(got) = case["got"].as_str() {
                let file = tempfile::NamedTempFile::new().unwrap();
                std::fs::write(&file, got).unwrap();
                assert_eq!(new.unwrap().is(file.path()).unwrap(), case["fits"].as_bool().unwrap(), "{}", words("why"));
            }
        }
        assert!(cases.len() > 20);
    }

    #[test]
    fn a_release_with_the_test_key_does_not_update() {
        assert_eq!(trusted(TEST, false), None);
        assert_eq!(trusted(TEST, true), Some(TEST));
        assert_eq!(trusted("another", false), Some("another"));
        assert_eq!(key().is_some(), KEY != TEST || cfg!(debug_assertions));
    }

    #[test]
    fn a_key_that_is_no_key_takes_nothing() {
        assert_eq!(newer(b"{}", b"", "erle.apk", "0.1.2", ""), None);
        assert_eq!(newer(b"{}", b"", "erle.apk", "0.1.2", "not a key"), None);
    }
}

//! The door. This types into whatever window has focus, so who gets in matters more than anything
//! behind it. `spec/Erle.tla`: NoKeyNoKeys, TooBigIsRefused.

use subtle::ConstantTimeEq;

/// Is this the phone that may type here? No key configured refuses everyone: it is not left open
/// because nobody set a variable. Compared in constant time.
pub fn allowed(configured: &str, given: Option<&str>) -> bool {
    let given = given.unwrap_or("");
    if configured.is_empty() || given.is_empty() {
        return false;
    }
    configured.as_bytes().ct_eq(given.as_bytes()).into()
}

/// A page from somewhere else may not post here. No `Origin` is a program, not a page, and passes.
/// The host is compared whole: `host.evil.example` is not `host`.
pub fn same_origin(origin: Option<&str>, host: Option<&str>) -> bool {
    let Some(origin) = origin else { return true };
    let Some(host) = host else { return false };
    match origin.split_once("://") {
        Some((_, authority)) => authority.eq_ignore_ascii_case(host.trim()),
        None => false,
    }
}

/// What the door says to a request, before any of its body is looked at.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Entry {
    In,
    Origin,
    Key,
    TooBig,
}

pub fn admit(configured: &str, given: Option<&str>, origin: Option<&str>, host: Option<&str>, length: Option<u64>, cap: u64) -> Entry {
    if !same_origin(origin, host) {
        Entry::Origin
    } else if !allowed(configured, given) {
        Entry::Key
    } else if length.is_some_and(|n| n > cap) {
        Entry::TooBig
    } else {
        Entry::In
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_key_configured_refuses_everything() {
        assert!(!allowed("", Some("anything")));
        assert!(!allowed("", None));
    }

    #[test]
    fn an_empty_or_missing_key_is_refused() {
        assert!(!allowed("right", Some("")));
        assert!(!allowed("right", None));
    }

    #[test]
    fn the_wrong_key_and_a_part_of_the_key_are_refused() {
        assert!(!allowed("rightright", Some("wrong")));
        assert!(!allowed("rightright", Some("right")));
        assert!(!allowed("right", Some("rightright")));
    }

    #[test]
    fn the_right_key_is_allowed() {
        assert!(allowed("right", Some("right")));
    }

    #[test]
    fn a_program_has_no_origin_and_passes() {
        assert!(same_origin(None, Some("100.64.0.12:8439")));
        assert!(same_origin(None, None));
    }

    #[test]
    fn a_page_from_here_passes_and_one_from_elsewhere_does_not() {
        assert!(same_origin(Some("https://100.64.0.12:8439"), Some("100.64.0.12:8439")));
        assert!(!same_origin(Some("https://evil.example"), Some("100.64.0.12:8439")));
    }

    #[test]
    fn a_host_that_only_begins_like_ours_is_elsewhere() {
        assert!(!same_origin(Some("http://127.0.0.1:8439.evil.example"), Some("127.0.0.1:8439")));
    }

    #[test]
    fn an_origin_with_no_host_to_compare_is_refused_not_a_crash() {
        assert!(!same_origin(Some("http://x"), None));
        assert!(!same_origin(Some("null"), Some("x")));
    }

    #[test]
    fn the_door_asks_in_order_origin_key_size() {
        let a = |given, origin, len| admit("k", given, origin, Some("h"), len, 10);
        assert_eq!(a(Some("k"), None, Some(10)), Entry::In);
        assert_eq!(a(Some("k"), None, None), Entry::In);
        assert_eq!(a(Some("k"), Some("http://other"), Some(1)), Entry::Origin);
        assert_eq!(a(Some("no"), None, Some(1)), Entry::Key);
        assert_eq!(a(Some("k"), None, Some(11)), Entry::TooBig);
        // Without the key, the size is not even answered.
        assert_eq!(a(None, None, Some(11)), Entry::Key);
    }
}

//! A recording as the recogniser wants it: 16 kHz, one voice, 16 bits, in a WAV.

pub const RATE: u32 = 16_000;

/// These samples as a file.
pub fn file(samples: &[u8]) -> Vec<u8> {
    let size = u32::try_from(samples.len()).unwrap_or(u32::MAX - 36);
    let mut out = Vec::with_capacity(samples.len() + 44);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(size + 36).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    for half in [1u16, 1] {
        out.extend_from_slice(&half.to_le_bytes());
    }
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * 2).to_le_bytes());
    for half in [2u16, 16] {
        out.extend_from_slice(&half.to_le_bytes());
    }
    out.extend_from_slice(b"data");
    out.extend_from_slice(&size.to_le_bytes());
    out.extend_from_slice(samples);
    out
}

/// The samples of a file that is so already. Nothing for any other: that one has to be decoded.
/// A recorder that was stopped short may not have written how long it is; then it is all there is.
pub fn samples(raw: &[u8]) -> Option<&[u8]> {
    let two = |at: usize| Some(u16::from_le_bytes(raw.get(at..at + 2)?.try_into().ok()?));
    let four = |at: usize| Some(u32::from_le_bytes(raw.get(at..at + 4)?.try_into().ok()?));
    if raw.get(..4)? != b"RIFF" || raw.get(8..12)? != b"WAVE" {
        return None;
    }
    let (mut at, mut fits) = (12, false);
    loop {
        let (name, size, from) = (raw.get(at..at + 4)?, four(at + 4)? as usize, at + 8);
        match name {
            b"fmt " => {
                // Plain samples say 1. The longer way of saying it has the 1 further on.
                let kind = if two(from)? == 0xFFFE && size >= 40 { two(from + 24)? } else { two(from)? };
                fits = (kind, two(from + 2)?, four(from + 4)?, two(from + 14)?) == (1, 1, RATE, 16);
            }
            b"data" => {
                let rest = &raw[from..];
                let long = if size == 0 || size > rest.len() { rest.len() } else { size };
                return fits.then(|| &rest[..long - long % 2]);
            }
            _ => {}
        }
        at = from.checked_add(size)?.checked_add(size % 2)?;
    }
}

/// What a microphone gave, `rate` times a second and `voices` side by side, as samples for a file.
pub fn heard(from: &[f32], voices: usize, rate: u32) -> Vec<u8> {
    let voices = voices.max(1);
    let one: Vec<f32> = from.chunks_exact(voices).map(|all| all.iter().sum::<f32>() / voices as f32).collect();
    let step = f64::from(rate.max(1)) / f64::from(RATE);
    let many = (one.len() as f64 / step) as usize;
    (0..many)
        .flat_map(|n| {
            // The mean of the stretch it stands for: what is too high to be heard so is not
            // folded down into the voice. From fewer samples, the nearest.
            let start = (n as f64 * step) as usize;
            let end = (((n + 1) as f64 * step) as usize).clamp(start + 1, one.len().max(start + 1));
            let part = one.get(start..end).unwrap_or(&[]);
            let mean = part.iter().sum::<f32>() / part.len().max(1) as f32;
            ((mean.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_reads_back_as_what_went_in() {
        let voice: Vec<u8> = (0..4000u16).flat_map(u16::to_le_bytes).collect();
        let whole = file(&voice);
        assert_eq!(whole.len(), voice.len() + 44);
        assert_eq!(samples(&whole), Some(&voice[..]));
        // Stopped before its length was written, and cut in the middle of a sample.
        for size in [0u32, u32::MAX] {
            let mut short = whole.clone();
            short[40..44].copy_from_slice(&size.to_le_bytes());
            assert_eq!(samples(&short), Some(&voice[..]));
            short.pop();
            assert_eq!(samples(&short), Some(&voice[..voice.len() - 2]));
        }
        // A Mac puts a filler before the samples.
        let mut filled = whole[..36].to_vec();
        filled.extend_from_slice(b"FLLR\x03\0\0\0abc\0");
        filled.extend_from_slice(&whole[36..]);
        assert_eq!(samples(&filled), Some(&voice[..]));
    }

    #[test]
    fn any_other_recording_is_not_taken_for_one() {
        let good = file(&[0; 100]);
        for (at, value) in [(20, 3u8), (22, 2), (24, 0x44), (34, 24), (0, b'X'), (8, b'A')] {
            let mut other = good.clone();
            other[at] = value;
            assert_eq!(samples(&other), None, "{at}");
        }
        for cut in 0..44 {
            assert_eq!(samples(&good[..cut]).map(<[u8]>::len).unwrap_or(0), 0);
        }
        assert_eq!(samples(b"\x1aE\xdf\xa3 a recording from the phone, which is not a WAV"), None);
        // One that says a part is longer than anything is.
        let mut huge = good;
        huge[16..20].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(samples(&huge), None);
    }

    #[test]
    fn a_microphone_of_any_kind_is_brought_to_what_the_recogniser_wants() {
        for (rate, voices) in [(48_000u32, 2usize), (44_100, 1), (16_000, 1), (96_000, 4), (8_000, 1)] {
            // A second of a tone of 200 Hz, the same in every channel.
            let tone: Vec<f32> = (0..rate).flat_map(|n| vec![(n as f32 / rate as f32 * 200.0 * std::f32::consts::TAU).sin() * 0.5; voices]).collect();
            let got: Vec<i16> = heard(&tone, voices, rate).chunks(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect();
            assert!((15_990..=16_000).contains(&got.len()), "{rate}: {}", got.len());
            let ups = got.windows(2).filter(|w| w[0] < 0 && w[1] >= 0).count();
            assert!((198..=201).contains(&ups), "{rate}: {ups} waves");
            assert!((15_000..=17_000).contains(got.iter().max().unwrap()), "{rate}: as loud as it was");
        }
        assert!(heard(&[], 2, 48_000).is_empty() && heard(&[0.1], 2, 48_000).is_empty());
        assert_eq!(heard(&[9.0, 9.0], 1, 16_000), [0xFF, 0x7F, 0xFF, 0x7F]);
    }
}

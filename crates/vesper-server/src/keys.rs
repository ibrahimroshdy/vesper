//! Random tokens, claim codes and the hashes the store keeps instead of them.

use base64::Engine;
use sha2::{Digest, Sha256};

/// 32 random bytes, base64url without padding: screen keys and session tokens.
pub fn random_token() -> String {
    let mut b = [0u8; 32];
    getrandom::fill(&mut b).expect("the OS random source is available");
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(b)
}

/// Only this is stored: a leaked database gives no working key or session.
pub fn hash(token: &str) -> String {
    let d = Sha256::digest(token.as_bytes());
    hex(&d)
}

pub fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    bytes.iter().fold(String::new(), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}

/// Letters and digits a person can read off a screen across a room: no I, O, 0 or 1.
pub const CODE_ALPHABET: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

/// Six characters from `CODE_ALPHABET` ("KQ7DXM").
pub fn claim_code() -> String {
    let mut b = [0u8; 6];
    getrandom::fill(&mut b).expect("the OS random source is available");
    // 32 symbols: the low five bits of each byte pick one evenly.
    b.iter()
        .map(|x| CODE_ALPHABET[(x & 31) as usize] as char)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_are_long_random_and_url_safe() {
        let (a, b) = (random_token(), random_token());
        assert_ne!(a, b);
        assert_eq!(a.len(), 43);
        assert!(a
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'));
    }

    #[test]
    fn hashes_are_sha256_hex() {
        assert_eq!(
            hash("abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn claim_codes_skip_letters_that_look_like_digits() {
        for _ in 0..500 {
            let c = claim_code();
            assert_eq!(c.len(), 6);
            assert!(!c.contains(['I', 'O', '0', '1']), "{c}");
            assert!(c.bytes().all(|b| CODE_ALPHABET.contains(&b)));
        }
    }
}

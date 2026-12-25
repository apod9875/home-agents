//! Tokens, keys and short codes.

use sha2::{Digest, Sha256};

pub const DEVICE: &str = "had_";
pub const AGENT: &str = "haa_";
pub const API_KEY: &str = "hak_";
pub const RECOVERY: &str = "har_";
pub const WEBHOOK: &str = "haw_";

/// Crockford base32: 32 symbols, so masking a random byte to 5 bits is unbiased,
/// and no I, L, O or U to misread.
const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

fn random_symbols(count: usize) -> String {
    let mut bytes = vec![0u8; count];
    // Without a working system random source no credential is safe to issue.
    getrandom::fill(&mut bytes).expect("system random source is unavailable");
    bytes.iter().map(|b| char::from(ALPHABET[usize::from(b & 31)])).collect()
}

/// A long-lived credential with 260 bits of randomness.
pub fn token(prefix: &str) -> String {
    format!("{prefix}{}", random_symbols(52))
}

/// A short code a person can read out, such as `7KQ2-MZ9X`.
pub fn code() -> String {
    let symbols = random_symbols(8);
    format!("{}-{}", &symbols[..4], &symbols[4..])
}

/// A code for an invite link. It lasts for days, so it is longer than the short codes.
pub fn invite() -> String {
    random_symbols(20)
}

/// Undo the usual typing differences before a code is looked up.
pub fn normalize_code(input: &str) -> String {
    input
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .map(|c| match c.to_ascii_uppercase() {
            'O' => '0',
            'I' | 'L' => '1',
            other => other,
        })
        .collect()
}

/// Plain SHA-256 is enough here: every input is random, not a chosen password.
/// Short codes also expire and their guesses are rate-limited.
pub fn hash(secret: &str) -> String {
    Sha256::digest(secret.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_survive_retyping() {
        assert_eq!(normalize_code(" 7kq2-mz9x "), "7KQ2MZ9X");
        assert_eq!(normalize_code("oil0"), "0110");
        let code = code();
        assert_eq!(code.len(), 9);
        assert_eq!(normalize_code(&code), code.replace('-', ""));
    }

    #[test]
    fn hash_is_sha256_hex() {
        assert_eq!(hash("abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }
}

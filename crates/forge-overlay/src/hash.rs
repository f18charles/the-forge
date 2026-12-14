use sha2::{Digest, Sha256};

/// Hex SHA-256 of the UTF-8 bytes. Stable so accept can compare user-reviewed hash.
pub fn hash_content(s: &str) -> String {
    let mut h = Sha256::new();
    h.update(s.as_bytes());
    hex::encode(h.finalize())
}

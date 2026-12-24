//! Landing library: build engine, config, server, and lifecycle.

pub mod build;
pub mod config;
pub mod csp;
pub mod favicon;
pub mod icons;
pub mod lifecycle;
pub mod pwa;
pub mod serve;
pub mod templates;
pub mod theme;
mod tls;

pub(crate) fn hex_encode(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

/// The tracked example config, embedded so `landing init` can write it out
/// and so the binary always has a template without external files.
pub const TEMPLATE_CONFIG: &str = include_str!("../config/landing.example.yml");

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};

    #[test]
    fn hex_encode_matches_known_sha256_vector() {
        assert_eq!(
            hex_encode(&Sha256::digest(b"abc")),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}

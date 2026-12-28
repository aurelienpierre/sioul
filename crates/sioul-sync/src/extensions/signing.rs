// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! An extension's signing key (docs/extensions.md, "Its own secret", the
//! signing key; 28 December 2026): the person's own application's RSA key,
//! for a service that signs each request (a bank's API through a licensed
//! account-information provider, RS256 JSON Web Tokens). Sioul reads it once
//! from the sign-in's form, keeps it as its PKCS#8 bytes in a keyring entry of
//! its own (`sioul_core::extensions::key_name`), never hands it back to the
//! extension, and signs what the extension asks with it: RSASSA-PKCS1-v1_5
//! with SHA-256, each signature checked with the public key before it leaves.

use base64::Engine as _;
use rsa::pkcs1::DecodeRsaPrivateKey;
use rsa::pkcs8::{DecodePrivateKey, EncodePrivateKey};
use rsa::signature::{SignatureEncoding, Signer, Verifier};
use rsa::traits::PublicKeyParts;

/// The sizes of key Sioul keeps, in bits: 2048 at least, and 4096 at most,
/// whose PKCS#8 bytes still fit a keyring entry on every system.
pub const SMALLEST_BITS: usize = 2048;
pub const LARGEST_BITS: usize = 4096;

/// The most bytes of what one signature signs (a JWT's header and claims).
pub const MOST_SIGNED: usize = 8 << 10;

/// A key's size in bits, from its modulus.
fn bits_of(key: &rsa::PrivateKey) -> usize {
    key.size() * 8
}

/// The PKCS#8 bytes of an RSA private key given as PEM, PKCS#8 (`BEGIN
/// PRIVATE KEY`) or PKCS#1 (`BEGIN RSA PRIVATE KEY`), of `SMALLEST_BITS` to
/// `LARGEST_BITS`; why not, in a few words that never hold the key.
pub fn key_der(pem: &str) -> Result<Vec<u8>, &'static str> {
    let pem = pem.trim();
    let key = rsa::PrivateKey::from_pkcs8_pem(pem).or_else(|_| rsa::PrivateKey::from_pkcs1_pem(pem)).map_err(|_| "not an RSA private key in PEM")?;
    let bits = bits_of(&key);
    if !(SMALLEST_BITS..=LARGEST_BITS).contains(&bits) {
        return Err("a key of another size than 2048 to 4096 bits");
    }
    key.to_pkcs8_der().map(|der| der.as_bytes().to_vec()).map_err(|_| "a key that cannot be written again")
}

/// `input` signed with the key of PKCS#8 bytes `der`, RS256, the signature
/// checked with the public key before it is given: URL-safe base64 without
/// padding, as a JSON Web Token carries it.
pub fn sign(der: &[u8], input: &[u8]) -> Result<String, &'static str> {
    let key = rsa::PrivateKey::from_pkcs8_der(der).map_err(|_| "its key does not read")?;
    let public = key.to_public_key();
    let signer = rsa::pkcs1v15::SigningKey::<rsa::sha2::Sha256>::new(key);
    let signature = signer.try_sign(input).map_err(|_| "the signature failed")?;
    rsa::pkcs1v15::VerifyingKey::<rsa::sha2::Sha256>::new(public).verify(input, &signature).map_err(|_| "a signature its own key does not verify")?;
    Ok(base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(signature.to_bytes()))
}

/// A 2048-bit key made the same at each run, in PKCS#8 PEM, for the
/// engine's tests (`extensions::tests`): never a real one.
#[cfg(test)]
pub(crate) fn stand_in_pem() -> String {
    use rsa::pkcs8::LineEnding;
    let key = rsa::PrivateKey::new(&mut tests::Stream(29), SMALLEST_BITS).expect("a stand-in key");
    key.to_pkcs8_pem(LineEnding::LF).expect("its PEM").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rsa::pkcs1::EncodeRsaPrivateKey;
    use rsa::pkcs8::LineEnding;

    /// A deterministic stand-in for the system's randomness: a key made the same at each run.
    pub(crate) struct Stream(pub(crate) u64);

    impl Stream {
        fn word(&mut self) -> u64 {
            self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        }
    }

    impl rsa::rand_core::TryRng for Stream {
        type Error = std::convert::Infallible;
        fn try_next_u32(&mut self) -> Result<u32, Self::Error> {
            Ok(self.word() as u32)
        }
        fn try_next_u64(&mut self) -> Result<u64, Self::Error> {
            Ok(self.word())
        }
        fn try_fill_bytes(&mut self, dest: &mut [u8]) -> Result<(), Self::Error> {
            for chunk in dest.chunks_mut(8) {
                let bytes = self.word().to_le_bytes();
                chunk.copy_from_slice(&bytes[..chunk.len()]);
            }
            Ok(())
        }
    }

    impl rsa::rand_core::TryCryptoRng for Stream {}

    /// A key read from PKCS#8 or PKCS#1 PEM, kept as PKCS#8 bytes; what it
    /// signs verifies with its public key and is the same each time (PKCS#1
    /// v1.5 is deterministic); a key too small, or no key, is refused.
    #[test]
    fn a_key_is_read_kept_and_signs_rs256() {
        let key = rsa::PrivateKey::new(&mut Stream(11), 2048).unwrap();
        let pkcs8 = key.to_pkcs8_pem(LineEnding::LF).unwrap();
        let pkcs1 = key.to_pkcs1_pem(LineEnding::CRLF).unwrap();
        let der = key_der(&pkcs8).unwrap();
        assert_eq!(key_der(&format!("\n  {}  \n", pkcs1.as_str())).unwrap(), der, "PKCS#1, spaces around: the same bytes");
        assert!(der.len() <= sioul_core::extensions::SECRET_BYTES);
        let input = b"eyJhbGciOiJSUzI1NiJ9.eyJpc3MiOiJleGFtcGxlIn0";
        let signature = sign(&der, input).unwrap();
        assert_eq!(signature, sign(&der, input).unwrap(), "deterministic");
        assert!(!signature.contains(['+', '/', '=']), "URL-safe, no padding");
        let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(&signature).unwrap();
        assert_eq!(bytes.len(), 256);
        let parsed = rsa::pkcs1v15::Signature::try_from(bytes.as_slice()).unwrap();
        assert!(rsa::pkcs1v15::VerifyingKey::<rsa::sha2::Sha256>::new(key.to_public_key()).verify(input, &parsed).is_ok());
        assert!(rsa::pkcs1v15::VerifyingKey::<rsa::sha2::Sha256>::new(key.to_public_key()).verify(b"another input", &parsed).is_err());
        let small = rsa::PrivateKey::new(&mut Stream(5), 1024).unwrap();
        assert_eq!(key_der(&small.to_pkcs8_pem(LineEnding::LF).unwrap()), Err("a key of another size than 2048 to 4096 bits"));
        assert_eq!(key_der("-----BEGIN PRIVATE KEY-----\nAAAA\n-----END PRIVATE KEY-----\n"), Err("not an RSA private key in PEM"));
        assert_eq!(sign(b"not a key", input), Err("its key does not read"));
    }
}

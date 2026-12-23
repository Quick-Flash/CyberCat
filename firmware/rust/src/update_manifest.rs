//! Signed metadata binds image digest, length, board and destination together.
use ed25519_dalek::{Signature, VerifyingKey};

pub const MANIFEST_SIZE: usize = 112;
const SIGNED_SIZE: usize = 48;

#[derive(Debug, PartialEq, Eq)]
pub struct Manifest {
    pub build: u32,
    pub length: u32,
    pub digest: [u8; 32],
}

impl Manifest {
    pub fn verify(
        bytes: &[u8; MANIFEST_SIZE],
        key: &[u8; 32],
        board: u8,
        slot: u8,
    ) -> Option<Self> {
        if &bytes[..4] != b"CCU1" || bytes[4] != board || bytes[5] != slot || bytes[6..8] != [0, 0]
        {
            return None;
        }
        let signature = Signature::from_slice(&bytes[SIGNED_SIZE..]).ok()?;
        VerifyingKey::from_bytes(key)
            .ok()?
            .verify_strict(&bytes[..SIGNED_SIZE], &signature)
            .ok()?;
        let build = u32::from_le_bytes(bytes[8..12].try_into().ok()?);
        let length = u32::from_le_bytes(bytes[12..16].try_into().ok()?);
        let digest = bytes[16..48].try_into().ok()?;
        if build == 0 || length < 4096 {
            return None;
        }
        Some(Self {
            build,
            length,
            digest,
        })
    }
}

pub fn release_key() -> Option<[u8; 32]> {
    let hex = option_env!("CYBERCAT_OTA_PUBLIC_KEY")?;
    if hex.len() != 64 {
        return None;
    }
    let mut key = [0; 32];
    for (index, pair) in hex.as_bytes().as_chunks::<2>().0.iter().enumerate() {
        key[index] = u8::from_str_radix(core::str::from_utf8(pair).ok()?, 16).ok()?;
    }
    Some(key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    #[test]
    fn signed_metadata_binds_every_field() {
        let key = SigningKey::from_bytes(&[7; 32]);
        let mut bytes = [0; MANIFEST_SIZE];
        bytes[..4].copy_from_slice(b"CCU1");
        bytes[4] = 3;
        bytes[8..12].copy_from_slice(&1002u32.to_le_bytes());
        bytes[12..16].copy_from_slice(&4096u32.to_le_bytes());
        bytes[16..48].fill(0x42);
        let signature = key.sign(&bytes[..SIGNED_SIZE]);
        bytes[SIGNED_SIZE..].copy_from_slice(&signature.to_bytes());
        let public = key.verifying_key().to_bytes();
        assert_eq!(
            Manifest::verify(&bytes, &public, 3, 0),
            Some(Manifest {
                build: 1002,
                length: 4096,
                digest: [0x42; 32]
            })
        );
        assert!(Manifest::verify(&bytes, &public, 2, 0).is_none());
        assert!(Manifest::verify(&bytes, &public, 3, 1).is_none());
        for index in 0..MANIFEST_SIZE {
            let mut altered = bytes;
            altered[index] ^= 1;
            assert!(Manifest::verify(&altered, &public, 3, 0).is_none());
        }
    }
}

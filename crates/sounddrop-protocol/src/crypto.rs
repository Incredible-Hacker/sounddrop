use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use hkdf::Hkdf;
use hmac::{Hmac, Mac};
use rand::rngs::OsRng;
use sha2::{Digest, Sha256};
use x25519_dalek::{PublicKey, StaticSecret};

use crate::ProtocolError;

type HmacSha256 = Hmac<Sha256>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    PcToPhone = 0,
    PhoneToPc = 1,
}

pub struct EphemeralKeypair {
    secret: StaticSecret,
    public: PublicKey,
}

impl EphemeralKeypair {
    pub fn generate() -> Self {
        let secret = StaticSecret::random_from_rng(OsRng);
        let public = PublicKey::from(&secret);
        Self { secret, public }
    }

    pub fn public_bytes(&self) -> [u8; 32] {
        self.public.to_bytes()
    }

    pub fn public_hex(&self) -> String {
        hex::encode(self.public_bytes())
    }

    pub fn diffie_hellman(&self, peer_public: &[u8; 32]) -> [u8; 32] {
        let peer = PublicKey::from(*peer_public);
        self.secret.diffie_hellman(&peer).to_bytes()
    }
}

pub fn decode_public_key_hex(s: &str) -> Result<[u8; 32], ProtocolError> {
    let bytes = hex::decode(s).map_err(|_| ProtocolError::InvalidKeyLength {
        expected: 32,
        actual: 0,
    })?;
    bytes
        .try_into()
        .map_err(|v: Vec<u8>| ProtocolError::InvalidKeyLength {
            expected: 32,
            actual: v.len(),
        })
}

pub fn compute_identity_fingerprint(pub_bytes: &[u8; 32]) -> String {
    let hash = Sha256::digest(pub_bytes);
    hex::encode(&hash[..16])
}

#[derive(Debug, Clone)]
pub struct SessionKeys {
    pub pc_to_phone: [u8; 32],
    pub phone_to_pc: [u8; 32],
}

pub fn derive_session_keys(
    shared_secret: &[u8; 32],
    client_pub: &[u8; 32],
    server_pub: &[u8; 32],
) -> Result<SessionKeys, ProtocolError> {
    let mut salt = [0u8; 64];
    salt[..32].copy_from_slice(client_pub);
    salt[32..].copy_from_slice(server_pub);

    let hk = Hkdf::<Sha256>::new(Some(&salt), shared_secret);
    let mut pc_to_phone = [0u8; 32];
    let mut phone_to_pc = [0u8; 32];

    hk.expand(b"sdp1-key-pc-to-phone", &mut pc_to_phone)
        .map_err(|_| ProtocolError::CryptoFailure)?;
    hk.expand(b"sdp1-key-phone-to-pc", &mut phone_to_pc)
        .map_err(|_| ProtocolError::CryptoFailure)?;

    Ok(SessionKeys {
        pc_to_phone,
        phone_to_pc,
    })
}

pub fn compute_pin_proof(
    shared_secret: &[u8; 32],
    pin: &str,
    client_pub: &[u8; 32],
    server_pub: &[u8; 32],
) -> Result<String, ProtocolError> {
    let mut mac = <HmacSha256 as Mac>::new_from_slice(shared_secret)
        .map_err(|_| ProtocolError::CryptoFailure)?;
    mac.update(b"sounddrop-pin-v1:");
    mac.update(pin.trim().as_bytes());
    mac.update(b":");
    mac.update(client_pub);
    mac.update(server_pub);
    Ok(hex::encode(mac.finalize().into_bytes()))
}

pub fn verify_pin_proof(
    shared_secret: &[u8; 32],
    pin: &str,
    client_pub: &[u8; 32],
    server_pub: &[u8; 32],
    provided_hex: &str,
) -> bool {
    let Ok(provided_bytes) = hex::decode(provided_hex.trim()) else {
        return false;
    };
    let Ok(mut mac) = <HmacSha256 as Mac>::new_from_slice(shared_secret) else {
        return false;
    };
    mac.update(b"sounddrop-pin-v1:");
    mac.update(pin.trim().as_bytes());
    mac.update(b":");
    mac.update(client_pub);
    mac.update(server_pub);
    mac.verify_slice(&provided_bytes).is_ok()
}

pub struct SessionCipher {
    pc_to_phone: ChaCha20Poly1305,
    phone_to_pc: ChaCha20Poly1305,
}

impl SessionCipher {
    pub fn new(keys: &SessionKeys) -> Self {
        Self {
            pc_to_phone: ChaCha20Poly1305::new(Key::from_slice(&keys.pc_to_phone)),
            phone_to_pc: ChaCha20Poly1305::new(Key::from_slice(&keys.phone_to_pc)),
        }
    }

    fn build_nonce(session_id: u32, direction: Direction, seq: u32) -> [u8; 12] {
        let mut nonce = [0u8; 12];
        nonce[0..4].copy_from_slice(&session_id.to_be_bytes());
        nonce[4] = direction as u8;
        nonce[8..12].copy_from_slice(&seq.to_be_bytes());
        nonce
    }

    fn cipher_for(&self, direction: Direction) -> &ChaCha20Poly1305 {
        match direction {
            Direction::PcToPhone => &self.pc_to_phone,
            Direction::PhoneToPc => &self.phone_to_pc,
        }
    }

    pub fn encrypt(
        &self,
        session_id: u32,
        direction: Direction,
        seq: u32,
        aad: &[u8],
        plaintext: &[u8],
    ) -> Result<Vec<u8>, ProtocolError> {
        let nonce_bytes = Self::build_nonce(session_id, direction, seq);
        let nonce = Nonce::from_slice(&nonce_bytes);
        self.cipher_for(direction)
            .encrypt(
                nonce,
                Payload {
                    msg: plaintext,
                    aad,
                },
            )
            .map_err(|_| ProtocolError::CryptoFailure)
    }

    pub fn decrypt(
        &self,
        session_id: u32,
        direction: Direction,
        seq: u32,
        aad: &[u8],
        ciphertext: &[u8],
    ) -> Result<Vec<u8>, ProtocolError> {
        let nonce_bytes = Self::build_nonce(session_id, direction, seq);
        let nonce = Nonce::from_slice(&nonce_bytes);
        self.cipher_for(direction)
            .decrypt(
                nonce,
                Payload {
                    msg: ciphertext,
                    aad,
                },
            )
            .map_err(|_| ProtocolError::CryptoFailure)
    }
}

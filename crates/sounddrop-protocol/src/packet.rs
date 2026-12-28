use crate::control::Codec;
use crate::crypto::{Direction, SessionCipher};
use crate::ProtocolError;

pub const MAGIC: [u8; 2] = *b"SD";
pub const PROTOCOL_VERSION: u8 = 1;
pub const HEADER_LEN: usize = 20;
pub const AEAD_TAG_LEN: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PacketFlags(pub u8);

impl PacketFlags {
    pub const NONE: Self = Self(0x00);
    pub const ENCRYPTED: Self = Self(0x01);
    pub const FEC: Self = Self(0x02);
    pub const DIR_PHONE_TO_PC: Self = Self(0x04);
    pub const SILENCE: Self = Self(0x08);

    pub fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub fn direction(self) -> Direction {
        if self.contains(Self::DIR_PHONE_TO_PC) {
            Direction::PhoneToPc
        } else {
            Direction::PcToPhone
        }
    }

    pub fn with(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PacketHeader {
    pub version: u8,
    pub flags: PacketFlags,
    pub codec: Codec,
    pub session_id: u32,
    pub seq: u32,
    pub timestamp_us: u64,
}

impl PacketHeader {
    pub fn encode(&self, out: &mut [u8; HEADER_LEN]) {
        out[0..2].copy_from_slice(&MAGIC);
        out[2] = ((self.version & 0x0F) << 4) | (self.flags.0 & 0x0F);
        out[3] = self.codec.to_id();
        out[4..8].copy_from_slice(&self.session_id.to_be_bytes());
        out[8..12].copy_from_slice(&self.seq.to_be_bytes());
        out[12..20].copy_from_slice(&self.timestamp_us.to_be_bytes());
    }

    pub fn decode(buf: &[u8]) -> Result<Self, ProtocolError> {
        if buf.len() < HEADER_LEN {
            return Err(ProtocolError::PacketTooShort {
                expected: HEADER_LEN,
                actual: buf.len(),
            });
        }
        if buf[0..2] != MAGIC {
            return Err(ProtocolError::InvalidMagic);
        }
        let version = buf[2] >> 4;
        if version != PROTOCOL_VERSION {
            return Err(ProtocolError::UnsupportedVersion(version));
        }
        let flags = PacketFlags(buf[2] & 0x0F);
        let codec = Codec::from_id(buf[3])?;
        let session_id = u32::from_be_bytes([buf[4], buf[5], buf[6], buf[7]]);
        let seq = u32::from_be_bytes([buf[8], buf[9], buf[10], buf[11]]);
        let timestamp_us = u64::from_be_bytes([
            buf[12], buf[13], buf[14], buf[15], buf[16], buf[17], buf[18], buf[19],
        ]);

        Ok(Self {
            version,
            flags,
            codec,
            session_id,
            seq,
            timestamp_us,
        })
    }
}

pub fn encode_media_packet(
    mut header: PacketHeader,
    payload: &[u8],
    cipher: Option<&SessionCipher>,
) -> Result<Vec<u8>, ProtocolError> {
    let mut header_bytes = [0u8; HEADER_LEN];
    if let Some(c) = cipher {
        header.flags = header.flags.with(PacketFlags::ENCRYPTED);
        header.encode(&mut header_bytes);
        let ciphertext = c.encrypt(
            header.session_id,
            header.flags.direction(),
            header.seq,
            &header_bytes,
            payload,
        )?;
        let mut out = Vec::with_capacity(HEADER_LEN + ciphertext.len());
        out.extend_from_slice(&header_bytes);
        out.extend_from_slice(&ciphertext);
        Ok(out)
    } else {
        header.flags = PacketFlags(header.flags.0 & !PacketFlags::ENCRYPTED.0);
        header.encode(&mut header_bytes);
        let mut out = Vec::with_capacity(HEADER_LEN + payload.len());
        out.extend_from_slice(&header_bytes);
        out.extend_from_slice(payload);
        Ok(out)
    }
}

pub fn decode_media_packet(
    raw: &[u8],
    cipher: Option<&SessionCipher>,
) -> Result<(PacketHeader, Vec<u8>), ProtocolError> {
    let header = PacketHeader::decode(raw)?;
    let header_bytes = &raw[..HEADER_LEN];
    let body = &raw[HEADER_LEN..];

    if header.flags.contains(PacketFlags::ENCRYPTED) {
        let c = cipher.ok_or(ProtocolError::CryptoFailure)?;
        if body.len() < AEAD_TAG_LEN {
            return Err(ProtocolError::PacketTooShort {
                expected: HEADER_LEN + AEAD_TAG_LEN,
                actual: raw.len(),
            });
        }
        let plaintext = c.decrypt(
            header.session_id,
            header.flags.direction(),
            header.seq,
            header_bytes,
            body,
        )?;
        Ok((header, plaintext))
    } else {
        Ok((header, body.to_vec()))
    }
}

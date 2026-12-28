pub mod control;
pub mod crypto;
pub mod packet;
pub mod pairing;

pub use control::{
    read_control_frame, write_control_frame, Codec, ControlCommand, ControlMessage, HelloPayload,
    PairChallengePayload, PairResponsePayload, PingPayload, PongPayload, SessionConfig,
    SessionReadyPayload, StreamDirection, TelemetryReport, TransportMode, MAX_CONTROL_FRAME_SIZE,
};
pub use crypto::{
    compute_identity_fingerprint, compute_pin_proof, derive_session_keys, verify_pin_proof,
    Direction, EphemeralKeypair, SessionCipher, SessionKeys,
};
pub use packet::{
    decode_media_packet, encode_media_packet, PacketFlags, PacketHeader, HEADER_LEN, MAGIC,
    PROTOCOL_VERSION,
};
pub use pairing::{generate_pin, PairingUri};

pub const DEFAULT_CONTROL_PORT: u16 = 59420;
pub const DEFAULT_MEDIA_UDP_PORT: u16 = 59421;
pub const DEFAULT_USB_MEDIA_TCP_PORT: u16 = 59422;
pub const MDNS_SERVICE_TYPE: &str = "_sounddrop._tcp.local.";

#[derive(Debug, thiserror::Error)]
pub enum ProtocolError {
    #[error("packet too short: expected at least {expected} bytes, got {actual}")]
    PacketTooShort { expected: usize, actual: usize },

    #[error("invalid packet magic bytes")]
    InvalidMagic,

    #[error("unsupported protocol version: {0}")]
    UnsupportedVersion(u8),

    #[error("unknown codec id: {0}")]
    UnknownCodec(u8),

    #[error("encryption/decryption failed (authentication tag mismatch)")]
    CryptoFailure,

    #[error("invalid key length: expected {expected} bytes, got {actual}")]
    InvalidKeyLength { expected: usize, actual: usize },

    #[error("invalid pairing URI: {0}")]
    InvalidPairingUri(String),

    #[error("control frame too large: {0} bytes (max {MAX_CONTROL_FRAME_SIZE})")]
    FrameTooLarge(usize),

    #[error("serialization error: {0}")]
    Serde(#[from] serde_json::Error),

    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
}

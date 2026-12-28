pub mod codec;
pub mod device;
pub mod jitter;
pub mod meter;

#[cfg(has_opus)]
mod opus_ffi;

#[cfg(all(target_os = "linux", feature = "pulse-backend"))]
pub mod linux_pulse;

#[cfg(all(
    not(any(target_os = "linux", target_os = "android")),
    feature = "cpal-backend"
))]
pub mod cpal_backend;

pub use codec::{opus_available, AudioDecoder, AudioEncoder};
pub use device::{
    activate_phone_only_routing, ensure_virtual_mic, ensure_virtual_speaker, list_audio_devices,
    open_capture_stream, open_virtual_mic_playback, restore_audio_routing, AudioDeviceInfo,
    CaptureStream, DeviceKind, PlaybackStream,
};
pub use jitter::{AdaptiveJitterBuffer, JitterConfig, JitterStats, PopResult};
pub use meter::{AudioLevels, LevelMeter};

#[derive(Debug, thiserror::Error)]
pub enum AudioError {
    #[error("audio device not found: {0}")]
    DeviceNotFound(String),

    #[error("codec error: {0}")]
    Codec(String),

    #[error("codec not available on this build: {0}")]
    CodecUnavailable(String),

    #[error("audio backend error: {0}")]
    Backend(String),

    #[error("invalid audio format: {0}")]
    InvalidFormat(String),

    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
}

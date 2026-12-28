pub mod adb;
pub mod discovery;
pub mod doctor;
pub mod engine;
pub mod usb_tether;

pub use adb::{list_adb_devices, setup_adb_reverse, AdbDevice};
pub use discovery::MdnsAdvertiser;
pub use doctor::{run_doctor, DoctorCheck, DoctorReport};
pub use engine::{
    EngineConfig, EngineEvent, EngineStatus, PairingInfo, PeerInfo, SoundDropEngine,
    TelemetrySnapshot,
};
pub use usb_tether::{detect_usb_tether_interfaces, UsbTetherInterface};

#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error("protocol error: {0}")]
    Protocol(#[from] sounddrop_protocol::ProtocolError),

    #[error("audio error: {0}")]
    Audio(#[from] sounddrop_audio::AudioError),

    #[error("io error: {0}")]
    Io(#[from] std::io::Error),

    #[error("engine already running")]
    AlreadyRunning,

    #[error("engine not running")]
    NotRunning,

    #[error("adb error: {0}")]
    Adb(String),

    #[error("discovery error: {0}")]
    Discovery(String),
}

use serde::{Deserialize, Serialize};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use crate::ProtocolError;

pub const MAX_CONTROL_FRAME_SIZE: usize = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Codec {
    Opus,
    Pcm16,
}

impl Codec {
    pub fn to_id(self) -> u8 {
        match self {
            Codec::Opus => 1,
            Codec::Pcm16 => 2,
        }
    }

    pub fn from_id(id: u8) -> Result<Self, ProtocolError> {
        match id {
            1 => Ok(Codec::Opus),
            2 => Ok(Codec::Pcm16),
            other => Err(ProtocolError::UnknownCodec(other)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransportMode {
    Udp,
    UsbTcp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StreamDirection {
    PcToPhone,
    PhoneToPc,
    Bidirectional,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HelloPayload {
    pub protocol_version: u8,
    pub app_version: String,
    pub device_name: String,
    pub os: String,
    pub public_key_hex: String,
    pub fingerprint: String,
    #[serde(default)]
    pub supports_opus: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PairChallengePayload {
    pub accepted: bool,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PairResponsePayload {
    pub pin_proof_hex: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionConfig {
    pub sample_rate: u32,
    pub channels: u16,
    pub codec: Codec,
    pub frame_ms: u16,
    pub bitrate_kbps: u32,
    pub transport: TransportMode,
    pub direction: StreamDirection,
    pub client_udp_port: Option<u16>,
}

impl Default for SessionConfig {
    fn default() -> Self {
        Self {
            sample_rate: 48_000,
            channels: 2,
            codec: Codec::Opus,
            frame_ms: 10,
            bitrate_kbps: 192,
            transport: TransportMode::Udp,
            direction: StreamDirection::PcToPhone,
            client_udp_port: None,
        }
    }
}

impl SessionConfig {
    pub fn samples_per_channel(&self) -> usize {
        ((self.sample_rate as u64 * self.frame_ms as u64) / 1000) as usize
    }

    pub fn pcm_frame_bytes(&self) -> usize {
        self.samples_per_channel() * self.channels as usize * 2
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionReadyPayload {
    pub session_id: u32,
    pub config: SessionConfig,
    pub server_udp_port: u16,
    pub server_usb_tcp_port: u16,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct PingPayload {
    pub t_us: u64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct PongPayload {
    pub t_us: u64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default)]
pub struct TelemetryReport {
    pub buffer_ms: f32,
    pub packet_loss_pct: f32,
    pub jitter_ms: f32,
    pub underruns: u64,
    #[serde(default)]
    pub rtt_ms: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ControlCommand {
    pub volume: Option<f32>,
    pub mute: Option<bool>,
    pub disconnect: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ControlMessage {
    Hello(HelloPayload),
    PairResponse(PairResponsePayload),
    PairChallenge(PairChallengePayload),
    SessionConfig(SessionConfig),
    SessionReady(SessionReadyPayload),
    Ping(PingPayload),
    Pong(PongPayload),
    TelemetryReport(TelemetryReport),
    ControlCommand(ControlCommand),
    Error { code: String, message: String },
}

pub async fn write_control_frame<W: AsyncWriteExt + Unpin>(
    writer: &mut W,
    msg: &ControlMessage,
) -> Result<(), ProtocolError> {
    let data = serde_json::to_vec(msg)?;
    if data.len() > MAX_CONTROL_FRAME_SIZE {
        return Err(ProtocolError::FrameTooLarge(data.len()));
    }
    let len = (data.len() as u32).to_be_bytes();
    writer.write_all(&len).await?;
    writer.write_all(&data).await?;
    writer.flush().await?;
    Ok(())
}

pub async fn read_control_frame<R: AsyncReadExt + Unpin>(
    reader: &mut R,
) -> Result<ControlMessage, ProtocolError> {
    let mut len_buf = [0u8; 4];
    reader.read_exact(&mut len_buf).await?;
    let len = u32::from_be_bytes(len_buf) as usize;
    if len > MAX_CONTROL_FRAME_SIZE {
        return Err(ProtocolError::FrameTooLarge(len));
    }
    let mut buf = vec![0u8; len];
    reader.read_exact(&mut buf).await?;
    let msg = serde_json::from_slice(&buf)?;
    Ok(msg)
}

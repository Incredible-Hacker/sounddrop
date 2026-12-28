use serde::{Deserialize, Serialize};

use crate::AudioError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeviceKind {
    OutputMonitor,
    VirtualSink,
    InputMic,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioDeviceInfo {
    pub id: String,
    pub name: String,
    pub description: String,
    pub kind: DeviceKind,
    pub is_default: bool,
    pub sample_rate: u32,
    pub channels: u16,
    pub warning: Option<String>,
}

pub trait CaptureStream: Send {
    fn read_frame(&mut self, out_pcm: &mut [i16]) -> Result<(), AudioError>;
}

pub trait PlaybackStream: Send {
    fn write_frame(&mut self, pcm: &[i16]) -> Result<(), AudioError>;
}

pub fn list_audio_devices() -> Result<Vec<AudioDeviceInfo>, AudioError> {
    #[cfg(all(target_os = "linux", feature = "pulse-backend"))]
    {
        crate::linux_pulse::list_devices()
    }
    #[cfg(all(
        not(any(target_os = "linux", target_os = "android")),
        feature = "cpal-backend"
    ))]
    {
        crate::cpal_backend::list_devices()
    }
    #[cfg(not(any(
        all(target_os = "linux", feature = "pulse-backend"),
        all(
            not(any(target_os = "linux", target_os = "android")),
            feature = "cpal-backend"
        )
    )))]
    {
        Ok(Vec::new())
    }
}

pub fn ensure_virtual_speaker() -> Result<String, AudioError> {
    #[cfg(all(target_os = "linux", feature = "pulse-backend"))]
    {
        crate::linux_pulse::ensure_virtual_speaker()
    }
    #[cfg(not(all(target_os = "linux", feature = "pulse-backend")))]
    {
        Err(AudioError::Backend(
            "virtual speaker is currently supported on Linux (PipeWire/PulseAudio)".into(),
        ))
    }
}

pub fn activate_phone_only_routing() -> Result<Option<String>, AudioError> {
    #[cfg(all(target_os = "linux", feature = "pulse-backend"))]
    {
        crate::linux_pulse::activate_phone_only_routing()
    }
    #[cfg(not(all(target_os = "linux", feature = "pulse-backend")))]
    {
        Ok(None)
    }
}

pub fn restore_audio_routing(previous_sink: &str) -> Result<(), AudioError> {
    #[cfg(all(target_os = "linux", feature = "pulse-backend"))]
    {
        crate::linux_pulse::restore_audio_routing(previous_sink)
    }
    #[cfg(not(all(target_os = "linux", feature = "pulse-backend")))]
    {
        let _ = previous_sink;
        Ok(())
    }
}

pub fn ensure_virtual_mic() -> Result<String, AudioError> {
    #[cfg(all(target_os = "linux", feature = "pulse-backend"))]
    {
        crate::linux_pulse::ensure_virtual_mic()
    }
    #[cfg(not(all(target_os = "linux", feature = "pulse-backend")))]
    {
        Err(AudioError::Backend(
            "virtual mic is currently supported on Linux (PipeWire/PulseAudio)".into(),
        ))
    }
}

pub fn open_capture_stream(
    device_id: Option<&str>,
    sample_rate: u32,
    channels: u16,
    frame_ms: u16,
) -> Result<Box<dyn CaptureStream>, AudioError> {
    #[cfg(all(target_os = "linux", feature = "pulse-backend"))]
    {
        let s = crate::linux_pulse::PulseCaptureStream::open(
            device_id,
            sample_rate,
            channels,
            frame_ms,
        )?;
        Ok(Box::new(s))
    }
    #[cfg(all(
        not(any(target_os = "linux", target_os = "android")),
        feature = "cpal-backend"
    ))]
    {
        let s = crate::cpal_backend::CpalCaptureStream::open(
            device_id,
            sample_rate,
            channels,
            frame_ms,
        )?;
        Ok(Box::new(s))
    }
    #[cfg(not(any(
        all(target_os = "linux", feature = "pulse-backend"),
        all(
            not(any(target_os = "linux", target_os = "android")),
            feature = "cpal-backend"
        )
    )))]
    {
        let _ = (device_id, sample_rate, channels, frame_ms);
        Err(AudioError::Backend(
            "no audio capture backend enabled on this target".into(),
        ))
    }
}

pub fn open_virtual_mic_playback(
    sample_rate: u32,
    channels: u16,
    frame_ms: u16,
) -> Result<Box<dyn PlaybackStream>, AudioError> {
    #[cfg(all(target_os = "linux", feature = "pulse-backend"))]
    {
        let sink = crate::linux_pulse::ensure_virtual_mic_sink()?;
        let s = crate::linux_pulse::PulsePlaybackStream::open(
            Some(&sink),
            sample_rate,
            channels,
            frame_ms,
        )?;
        Ok(Box::new(s))
    }
    #[cfg(not(all(target_os = "linux", feature = "pulse-backend")))]
    {
        let _ = (sample_rate, channels, frame_ms);
        Err(AudioError::Backend(
            "virtual mic playback is currently supported on Linux (PipeWire/PulseAudio)".into(),
        ))
    }
}

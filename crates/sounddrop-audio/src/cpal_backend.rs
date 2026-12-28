use cpal::traits::{DeviceTrait, HostTrait};

use crate::device::{AudioDeviceInfo, CaptureStream, DeviceKind};
use crate::AudioError;

pub fn list_devices() -> Result<Vec<AudioDeviceInfo>, AudioError> {
    let host = cpal::default_host();
    let mut devices = Vec::new();
    if let Ok(inputs) = host.input_devices() {
        for (idx, dev) in inputs.enumerate() {
            let name = dev.name().unwrap_or_else(|_| format!("Input Device {idx}"));
            devices.push(AudioDeviceInfo {
                id: name.clone(),
                name: name.clone(),
                description: name,
                kind: DeviceKind::InputMic,
                is_default: idx == 0,
                sample_rate: 48_000,
                channels: 2,
                warning: Some("Cross-platform fallback capture device".into()),
            });
        }
    }
    Ok(devices)
}

pub struct CpalCaptureStream;

impl CpalCaptureStream {
    pub fn open(
        _device_id: Option<&str>,
        _sample_rate: u32,
        _channels: u16,
        _frame_ms: u16,
    ) -> Result<Self, AudioError> {
        Err(AudioError::Backend(
            "CPAL live capture streaming will be finalized in the platform CI backend".into(),
        ))
    }
}

impl CaptureStream for CpalCaptureStream {
    fn read_frame(&mut self, _out_pcm: &mut [i16]) -> Result<(), AudioError> {
        Err(AudioError::Backend("not implemented".into()))
    }
}

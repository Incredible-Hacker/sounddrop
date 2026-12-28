use std::process::Command;

use libpulse_binding::def::BufferAttr;
use libpulse_binding::sample::{Format, Spec};
use libpulse_binding::stream::Direction;
use libpulse_simple_binding::Simple;

use crate::device::{AudioDeviceInfo, CaptureStream, DeviceKind, PlaybackStream};
use crate::AudioError;

pub const VIRTUAL_SPEAKER_SINK: &str = "sounddrop_speaker";
pub const VIRTUAL_MIC_SINK: &str = "sounddrop_virtual_mic_sink";
pub const VIRTUAL_MIC_SOURCE: &str = "sounddrop_virtual_mic";

fn run_pactl(args: &[&str]) -> Result<String, AudioError> {
    let output = Command::new("pactl")
        .args(args)
        .output()
        .map_err(|e| AudioError::Backend(format!("failed to execute pactl: {e}")))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(AudioError::Backend(format!(
            "pactl {} failed: {}",
            args.join(" "),
            stderr.trim()
        )));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn default_sink_name() -> Option<String> {
    let out = run_pactl(&["get-default-sink"]).ok()?;
    let trimmed = out.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

pub fn list_devices() -> Result<Vec<AudioDeviceInfo>, AudioError> {
    let default_sink = default_sink_name();
    let default_monitor = default_sink.as_deref().map(|s| format!("{s}.monitor"));

    let raw = run_pactl(&["list", "sources"])?;
    let mut devices = Vec::new();

    let mut current_name: Option<String> = None;
    let mut current_desc: Option<String> = None;
    let mut current_spec_rate: u32 = 48_000;
    let mut current_channels: u16 = 2;

    let flush = |devices: &mut Vec<AudioDeviceInfo>,
                 name: Option<String>,
                 desc: Option<String>,
                 rate: u32,
                 channels: u16| {
        if let Some(id) = name {
            if id == VIRTUAL_MIC_SOURCE || id == format!("{VIRTUAL_MIC_SINK}.monitor") {
                return;
            }
            let description = desc.unwrap_or_else(|| id.clone());
            let (kind, warning) = if id == format!("{VIRTUAL_SPEAKER_SINK}.monitor") {
                (DeviceKind::VirtualSink, None)
            } else if id.ends_with(".monitor") {
                (DeviceKind::OutputMonitor, None)
            } else {
                (
                    DeviceKind::InputMic,
                    Some("Physical microphone — may cause acoustic feedback loop if streaming to a phone speaker.".into()),
                )
            };
            let is_default = default_monitor.as_deref() == Some(id.as_str());
            let friendly_name = if kind == DeviceKind::VirtualSink {
                "SoundDrop Virtual Speaker (Phone Only)".to_string()
            } else if kind == DeviceKind::OutputMonitor {
                description
                    .strip_prefix("Monitor of ")
                    .unwrap_or(&description)
                    .to_string()
            } else {
                description.clone()
            };

            devices.push(AudioDeviceInfo {
                id,
                name: friendly_name,
                description,
                kind,
                is_default,
                sample_rate: rate,
                channels,
                warning,
            });
        }
    };

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("Source #") {
            flush(
                &mut devices,
                current_name.take(),
                current_desc.take(),
                current_spec_rate,
                current_channels,
            );
            current_spec_rate = 48_000;
            current_channels = 2;
        } else if let Some(val) = trimmed.strip_prefix("Name:") {
            current_name = Some(val.trim().to_string());
        } else if let Some(val) = trimmed.strip_prefix("Description:") {
            current_desc = Some(val.trim().to_string());
        } else if let Some(val) = trimmed.strip_prefix("Sample Specification:") {
            for tok in val.split_whitespace() {
                if let Some(hz) = tok.strip_suffix("Hz") {
                    if let Ok(r) = hz.parse::<u32>() {
                        current_spec_rate = r;
                    }
                } else if let Some(ch) = tok.strip_suffix("ch") {
                    if let Ok(c) = ch.parse::<u16>() {
                        current_channels = c;
                    }
                }
            }
        }
    }
    flush(
        &mut devices,
        current_name.take(),
        current_desc.take(),
        current_spec_rate,
        current_channels,
    );

    // Sort: Default OutputMonitor first, then other OutputMonitors, then VirtualSink, then InputMics.
    devices.sort_by_key(|d| {
        let kind_rank = match d.kind {
            DeviceKind::OutputMonitor => 0,
            DeviceKind::VirtualSink => 1,
            DeviceKind::InputMic => 2,
        };
        (kind_rank, !d.is_default, d.name.to_lowercase())
    });

    Ok(devices)
}

fn sink_exists(name: &str) -> bool {
    run_pactl(&["list", "sinks", "short"])
        .map(|s| s.lines().any(|l| l.split_whitespace().nth(1) == Some(name)))
        .unwrap_or(false)
}

fn source_exists(name: &str) -> bool {
    run_pactl(&["list", "sources", "short"])
        .map(|s| s.lines().any(|l| l.split_whitespace().nth(1) == Some(name)))
        .unwrap_or(false)
}

pub fn ensure_virtual_speaker() -> Result<String, AudioError> {
    if !sink_exists(VIRTUAL_SPEAKER_SINK) {
        run_pactl(&[
            "load-module",
            "module-null-sink",
            &format!("sink_name={VIRTUAL_SPEAKER_SINK}"),
            "sink_properties=device.description=SoundDrop_Speaker",
            "rate=48000",
            "channels=2",
        ])?;
    }
    Ok(format!("{VIRTUAL_SPEAKER_SINK}.monitor"))
}

fn sink_id_by_name(name: &str) -> Option<String> {
    let out = run_pactl(&["list", "sinks", "short"]).ok()?;
    for line in out.lines() {
        let mut parts = line.split_whitespace();
        let id = parts.next()?;
        let sname = parts.next()?;
        if sname == name {
            return Some(id.to_string());
        }
    }
    None
}

fn move_app_sink_inputs(target_sink: &str, only_from_sink: Option<&str>) {
    let only_sink_id = only_from_sink.and_then(sink_id_by_name);
    let Ok(raw) = run_pactl(&["list", "sink-inputs"]) else {
        return;
    };

    let mut current_id: Option<String> = None;
    let mut current_sink_id: Option<String> = None;
    let mut skip = false;

    let flush = |id: Option<String>, sink_id: Option<String>, should_skip: bool| {
        if should_skip {
            return;
        }
        let Some(id) = id else {
            return;
        };
        if let Some(ref req_sink) = only_sink_id {
            if sink_id.as_deref() != Some(req_sink.as_str()) {
                return;
            }
        }
        let _ = run_pactl(&["move-sink-input", &id, target_sink]);
    };

    for line in raw.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("Sink Input #") {
            flush(current_id.take(), current_sink_id.take(), skip);
            current_id = Some(rest.trim().to_string());
            current_sink_id = None;
            skip = false;
        } else if let Some(rest) = trimmed.strip_prefix("Sink:") {
            current_sink_id = Some(rest.trim().to_string());
        } else if trimmed == "node.name = \"audiorelay_source\"" {
            skip = true;
        }
    }
    flush(current_id.take(), current_sink_id.take(), skip);
}

pub fn activate_phone_only_routing() -> Result<Option<String>, AudioError> {
    ensure_virtual_speaker()?;
    let prev = default_sink_name().filter(|s| s != VIRTUAL_SPEAKER_SINK);
    run_pactl(&["set-default-sink", VIRTUAL_SPEAKER_SINK])?;
    move_app_sink_inputs(VIRTUAL_SPEAKER_SINK, None);
    Ok(prev)
}

pub fn restore_audio_routing(previous_sink: &str) -> Result<(), AudioError> {
    if previous_sink.is_empty() || previous_sink == VIRTUAL_SPEAKER_SINK {
        return Ok(());
    }
    if !sink_exists(previous_sink) {
        return Ok(());
    }
    run_pactl(&["set-default-sink", previous_sink])?;
    move_app_sink_inputs(previous_sink, Some(VIRTUAL_SPEAKER_SINK));
    Ok(())
}

pub fn ensure_virtual_mic_sink() -> Result<String, AudioError> {
    if !sink_exists(VIRTUAL_MIC_SINK) {
        run_pactl(&[
            "load-module",
            "module-null-sink",
            &format!("sink_name={VIRTUAL_MIC_SINK}"),
            "sink_properties=device.description=SoundDrop_Mic_Sink",
            "rate=48000",
            "channels=2",
        ])?;
    }
    Ok(VIRTUAL_MIC_SINK.to_string())
}

pub fn ensure_virtual_mic() -> Result<String, AudioError> {
    ensure_virtual_mic_sink()?;
    if !source_exists(VIRTUAL_MIC_SOURCE) {
        run_pactl(&[
            "load-module",
            "module-remap-source",
            &format!("master={VIRTUAL_MIC_SINK}.monitor"),
            &format!("source_name={VIRTUAL_MIC_SOURCE}"),
            "source_properties=device.description=SoundDrop_Virtual_Mic",
            "rate=48000",
            "channels=2",
        ])?;
    }
    Ok(VIRTUAL_MIC_SOURCE.to_string())
}

pub struct PulseCaptureStream {
    simple: Simple,
    raw_buf: Vec<u8>,
}

// libpulse Simple owns its connection exclusively per stream thread.
unsafe impl Send for PulseCaptureStream {}

impl PulseCaptureStream {
    pub fn open(
        device_id: Option<&str>,
        sample_rate: u32,
        channels: u16,
        frame_ms: u16,
    ) -> Result<Self, AudioError> {
        let spec = Spec {
            format: Format::S16le,
            channels: channels as u8,
            rate: sample_rate,
        };
        if !spec.is_valid() {
            return Err(AudioError::InvalidFormat("invalid PulseAudio spec".into()));
        }
        let frame_bytes =
            ((sample_rate as u64 * frame_ms as u64) / 1000) as usize * channels as usize * 2;
        let attr = BufferAttr {
            maxlength: (frame_bytes * 4) as u32,
            tlength: u32::MAX,
            prebuf: u32::MAX,
            minreq: u32::MAX,
            fragsize: frame_bytes as u32,
        };
        let simple = Simple::new(
            None,
            "SoundDrop",
            Direction::Record,
            device_id,
            "SoundDrop Audio Capture",
            &spec,
            None,
            Some(&attr),
        )
        .map_err(|e| AudioError::Backend(format!("failed to open PulseAudio capture: {e}")))?;

        Ok(Self {
            simple,
            raw_buf: vec![0u8; frame_bytes],
        })
    }
}

impl CaptureStream for PulseCaptureStream {
    fn read_frame(&mut self, out_pcm: &mut [i16]) -> Result<(), AudioError> {
        let needed = out_pcm.len() * 2;
        if self.raw_buf.len() != needed {
            self.raw_buf.resize(needed, 0);
        }
        self.simple
            .read(&mut self.raw_buf)
            .map_err(|e| AudioError::Backend(format!("PulseAudio read error: {e}")))?;
        for (dst, chunk) in out_pcm.iter_mut().zip(self.raw_buf.as_chunks::<2>().0) {
            *dst = i16::from_le_bytes(*chunk);
        }
        Ok(())
    }
}

pub struct PulsePlaybackStream {
    simple: Simple,
    raw_buf: Vec<u8>,
}

unsafe impl Send for PulsePlaybackStream {}

impl PulsePlaybackStream {
    pub fn open(
        device_id: Option<&str>,
        sample_rate: u32,
        channels: u16,
        frame_ms: u16,
    ) -> Result<Self, AudioError> {
        let spec = Spec {
            format: Format::S16le,
            channels: channels as u8,
            rate: sample_rate,
        };
        let frame_bytes =
            ((sample_rate as u64 * frame_ms as u64) / 1000) as usize * channels as usize * 2;
        let attr = BufferAttr {
            maxlength: (frame_bytes * 6) as u32,
            tlength: (frame_bytes * 2) as u32,
            prebuf: frame_bytes as u32,
            minreq: frame_bytes as u32,
            fragsize: u32::MAX,
        };
        let simple = Simple::new(
            None,
            "SoundDrop",
            Direction::Playback,
            device_id,
            "SoundDrop Virtual Mic Output",
            &spec,
            None,
            Some(&attr),
        )
        .map_err(|e| AudioError::Backend(format!("failed to open PulseAudio playback: {e}")))?;

        Ok(Self {
            simple,
            raw_buf: vec![0u8; frame_bytes],
        })
    }
}

impl PlaybackStream for PulsePlaybackStream {
    fn write_frame(&mut self, pcm: &[i16]) -> Result<(), AudioError> {
        self.raw_buf.clear();
        self.raw_buf.reserve(pcm.len() * 2);
        for &s in pcm {
            self.raw_buf.extend_from_slice(&s.to_le_bytes());
        }
        self.simple
            .write(&self.raw_buf)
            .map_err(|e| AudioError::Backend(format!("PulseAudio write error: {e}")))
    }
}

use std::process::Command;

use serde::{Deserialize, Serialize};
use sounddrop_protocol::{DEFAULT_CONTROL_PORT, DEFAULT_USB_MEDIA_TCP_PORT};

use crate::CoreError;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AdbDevice {
    pub serial: String,
    pub state: String,
    pub model: String,
    pub product: String,
    pub tunnel_active: bool,
}

pub fn adb_available() -> bool {
    Command::new("adb")
        .arg("version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

pub fn list_adb_devices() -> Result<Vec<AdbDevice>, CoreError> {
    let output = Command::new("adb")
        .args(["devices", "-l"])
        .output()
        .map_err(|e| CoreError::Adb(format!("failed to invoke adb: {e}")))?;

    if !output.status.success() {
        return Err(CoreError::Adb(
            String::from_utf8_lossy(&output.stderr).trim().to_string(),
        ));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut devices = Vec::new();
    for line in stdout.lines().skip(1) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let Some(serial) = parts.next() else {
            continue;
        };
        let Some(state) = parts.next() else {
            continue;
        };
        let mut model = "Android Device".to_string();
        let mut product = String::new();
        for kv in parts {
            if let Some(m) = kv.strip_prefix("model:") {
                model = m.replace('_', " ");
            } else if let Some(p) = kv.strip_prefix("product:") {
                product = p.to_string();
            }
        }
        let tunnel_active = if state == "device" {
            is_reverse_active(serial)
        } else {
            false
        };
        devices.push(AdbDevice {
            serial: serial.to_string(),
            state: state.to_string(),
            model,
            product,
            tunnel_active,
        });
    }
    Ok(devices)
}

fn is_reverse_active(serial: &str) -> bool {
    let Ok(out) = Command::new("adb")
        .args(["-s", serial, "reverse", "--list"])
        .output()
    else {
        return false;
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let ctrl = format!("tcp:{DEFAULT_CONTROL_PORT}");
    let media = format!("tcp:{DEFAULT_USB_MEDIA_TCP_PORT}");
    text.contains(&ctrl) && text.contains(&media)
}

pub fn setup_adb_reverse(
    serial: Option<&str>,
    control_port: u16,
    usb_media_port: u16,
) -> Result<Vec<String>, CoreError> {
    let targets: Vec<String> = match serial {
        Some(s) => vec![s.to_string()],
        None => list_adb_devices()?
            .into_iter()
            .filter(|d| d.state == "device")
            .map(|d| d.serial)
            .collect(),
    };

    if targets.is_empty() {
        return Err(CoreError::Adb(
            "no authorized Android USB devices found (enable USB Debugging on phone)".into(),
        ));
    }

    let mut configured = Vec::new();
    for s in targets {
        for port in [control_port, usb_media_port] {
            let spec = format!("tcp:{port}");
            let out = Command::new("adb")
                .args(["-s", &s, "reverse", &spec, &spec])
                .output()
                .map_err(|e| CoreError::Adb(format!("adb reverse failed for {s}: {e}")))?;
            if !out.status.success() {
                return Err(CoreError::Adb(format!(
                    "adb -s {s} reverse {spec} failed: {}",
                    String::from_utf8_lossy(&out.stderr).trim()
                )));
            }
        }
        configured.push(s);
    }
    Ok(configured)
}

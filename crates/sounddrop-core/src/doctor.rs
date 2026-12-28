use std::process::Command;

use serde::{Deserialize, Serialize};
use sounddrop_audio::{list_audio_devices, opus_available, DeviceKind};
use sounddrop_protocol::{
    DEFAULT_CONTROL_PORT, DEFAULT_MEDIA_UDP_PORT, DEFAULT_USB_MEDIA_TCP_PORT,
};

use crate::adb::{adb_available, list_adb_devices};
use crate::usb_tether::detect_usb_tether_interfaces;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DoctorCheck {
    pub name: String,
    pub status: String, // "ok" | "warn" | "error"
    pub detail: String,
    pub hint: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DoctorReport {
    pub checks: Vec<DoctorCheck>,
    pub local_ips: Vec<String>,
    pub firewall_commands: Vec<String>,
    pub overall_ok: bool,
}

pub fn detect_local_ips() -> Vec<String> {
    let mut ips = Vec::new();
    if let Ok(primary) = local_ip_address::local_ip() {
        if primary.is_ipv4() && !primary.is_loopback() {
            ips.push(primary.to_string());
        }
    }
    if let Ok(all) = local_ip_address::list_afinet_netifas() {
        for (_name, ip) in all {
            if ip.is_ipv4() && !ip.is_loopback() {
                let s = ip.to_string();
                if !ips.contains(&s) {
                    ips.push(s);
                }
            }
        }
    }
    ips
}

pub fn run_doctor() -> DoctorReport {
    let mut checks = Vec::new();
    let local_ips = detect_local_ips();
    let mut firewall_commands = Vec::new();

    // 1. Audio subsystem
    match list_audio_devices() {
        Ok(devs) => {
            let monitors = devs
                .iter()
                .filter(|d| d.kind == DeviceKind::OutputMonitor)
                .count();
            if monitors > 0 {
                checks.push(DoctorCheck {
                    name: "Audio Output Monitors".into(),
                    status: "ok".into(),
                    detail: format!(
                        "{monitors} system output monitor(s) ready for clean streaming."
                    ),
                    hint: None,
                });
            } else {
                checks.push(DoctorCheck {
                    name: "Audio Output Monitors".into(),
                    status: "warn".into(),
                    detail: "No output monitor sources detected.".into(),
                    hint: Some("Enable SoundDrop Virtual Speaker mode or verify PipeWire/PulseAudio is running.".into()),
                });
            }
        }
        Err(e) => {
            checks.push(DoctorCheck {
                name: "Audio Subsystem".into(),
                status: "error".into(),
                detail: format!("Failed to enumerate devices: {e}"),
                hint: Some(
                    "Check PipeWire/PulseAudio service with: systemctl --user status pipewire"
                        .into(),
                ),
            });
        }
    }

    // 2. Opus codec
    checks.push(if opus_available() {
        DoctorCheck {
            name: "Opus Low-Delay Codec".into(),
            status: "ok".into(),
            detail: "libopus linked with RESTRICTED_LOWDELAY, In-Band FEC, and PLC.".into(),
            hint: None,
        }
    } else {
        DoctorCheck {
            name: "Opus Low-Delay Codec".into(),
            status: "warn".into(),
            detail: "Built without libopus; Lossless PCM16 mode active.".into(),
            hint: Some(
                "Install libopus development headers and rebuild for compressed Wi-Fi streaming."
                    .into(),
            ),
        }
    });

    // 3. Local network
    if local_ips.is_empty() {
        checks.push(DoctorCheck {
            name: "Network Interfaces".into(),
            status: "warn".into(),
            detail: "No non-loopback IPv4 address detected.".into(),
            hint: Some("Connect to Wi-Fi/Ethernet or use USB ADB mode.".into()),
        });
    } else {
        checks.push(DoctorCheck {
            name: "Network Interfaces".into(),
            status: "ok".into(),
            detail: format!("IPv4: {}", local_ips.join(", ")),
            hint: None,
        });
    }

    // 4. Firewall check (Linux UFW)
    #[cfg(target_os = "linux")]
    {
        let ufw_enabled = std::fs::read_to_string("/etc/ufw/ufw.conf")
            .map(|c| c.lines().any(|l| l.trim() == "ENABLED=yes"))
            .unwrap_or(false);
        if ufw_enabled {
            let rules = std::fs::read_to_string("/etc/ufw/user.rules").unwrap_or_default();
            let has_ctrl = rules.contains(&DEFAULT_CONTROL_PORT.to_string());
            let has_udp = rules.contains(&DEFAULT_MEDIA_UDP_PORT.to_string());
            if has_ctrl && has_udp {
                checks.push(DoctorCheck {
                    name: "Firewall (UFW)".into(),
                    status: "ok".into(),
                    detail: format!(
                        "Ports {DEFAULT_CONTROL_PORT}/tcp and {DEFAULT_MEDIA_UDP_PORT}/udp allowed."
                    ),
                    hint: None,
                });
            } else {
                let subnet = local_ips
                    .first()
                    .and_then(|ip| {
                        let parts: Vec<&str> = ip.split('.').collect();
                        if parts.len() == 4 {
                            Some(format!("{}.{}.{}.0/24", parts[0], parts[1], parts[2]))
                        } else {
                            None
                        }
                    })
                    .unwrap_or_else(|| "192.168.1.0/24".into());
                firewall_commands.push(format!(
                    "sudo ufw allow from {subnet} to any port {DEFAULT_CONTROL_PORT} proto tcp"
                ));
                firewall_commands.push(format!(
                    "sudo ufw allow from {subnet} to any port {DEFAULT_MEDIA_UDP_PORT} proto udp"
                ));
                firewall_commands.push(format!(
                    "sudo ufw allow in on lo to any port {DEFAULT_USB_MEDIA_TCP_PORT} proto tcp"
                ));
                firewall_commands.push("sudo ufw reload".into());

                checks.push(DoctorCheck {
                    name: "Firewall (UFW)".into(),
                    status: "warn".into(),
                    detail: format!(
                        "UFW is active and SoundDrop LAN ports ({DEFAULT_CONTROL_PORT}/tcp, {DEFAULT_MEDIA_UDP_PORT}/udp) are not allowed yet."
                    ),
                    hint: Some("Run the UFW commands below for Wi-Fi, or use USB ADB mode (no firewall rule needed).".into()),
                });
            }
        } else {
            let active = Command::new("systemctl")
                .args(["is-active", "firewalld"])
                .output()
                .map(|o| String::from_utf8_lossy(&o.stdout).trim() == "active")
                .unwrap_or(false);
            checks.push(DoctorCheck {
                name: "Firewall".into(),
                status: "ok".into(),
                detail: if active {
                    "firewalld active (open 59420/tcp and 59421/udp if needed).".into()
                } else {
                    "No blocking UFW policy detected.".into()
                },
                hint: None,
            });
        }
    }

    // 5. ADB USB Mode
    if adb_available() {
        match list_adb_devices() {
            Ok(devs) if !devs.is_empty() => {
                let summary: Vec<String> = devs
                    .iter()
                    .map(|d| format!("{} ({})", d.model, d.state))
                    .collect();
                checks.push(DoctorCheck {
                    name: "USB ADB Bridge".into(),
                    status: "ok".into(),
                    detail: format!("Connected: {}", summary.join(", ")),
                    hint: None,
                });
            }
            Ok(_) => {
                checks.push(DoctorCheck {
                    name: "USB ADB Bridge".into(),
                    status: "ok".into(),
                    detail: "adb installed; plug in Android phone with USB Debugging for sub-5ms USB audio.".into(),
                    hint: None,
                });
            }
            Err(e) => {
                checks.push(DoctorCheck {
                    name: "USB ADB Bridge".into(),
                    status: "warn".into(),
                    detail: format!("adb error: {e}"),
                    hint: None,
                });
            }
        }
    } else {
        checks.push(DoctorCheck {
            name: "USB ADB Bridge".into(),
            status: "warn".into(),
            detail: "adb not found on PATH.".into(),
            hint: Some("Install android-tools / platform-tools for zero-config USB mode.".into()),
        });
    }

    // 6. USB Tethering
    let usb_tethers = detect_usb_tether_interfaces();
    if usb_tethers.is_empty() {
        checks.push(DoctorCheck {
            name: "USB Tethering".into(),
            status: "ok".into(),
            detail: "Not active (enable USB Tethering on phone for zero-jitter direct IP audio)."
                .into(),
            hint: None,
        });
    } else {
        for u in &usb_tethers {
            if u.firewall_allowed {
                checks.push(DoctorCheck {
                    name: format!("USB Tethering ({})", u.interface),
                    status: "ok".into(),
                    detail: format!("Ready at {} (driver: {}).", u.ip, u.driver),
                    hint: None,
                });
            } else {
                if let Some(cmd) = &u.firewall_command {
                    firewall_commands.push(cmd.clone());
                }
                checks.push(DoctorCheck {
                    name: format!("USB Tethering ({})", u.interface),
                    status: "warn".into(),
                    detail: format!(
                        "Active at {}, but UFW does not allow traffic on {} yet.",
                        u.ip, u.interface
                    ),
                    hint: u.firewall_command.clone(),
                });
            }
        }
    }

    let overall_ok = checks.iter().all(|c| c.status != "error");
    DoctorReport {
        checks,
        local_ips,
        firewall_commands,
        overall_ok,
    }
}

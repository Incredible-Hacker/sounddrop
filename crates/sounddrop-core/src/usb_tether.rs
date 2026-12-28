use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UsbTetherInterface {
    pub interface: String,
    pub ip: String,
    pub driver: String,
    pub firewall_allowed: bool,
    pub firewall_command: Option<String>,
}

pub fn is_usb_iface_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    if lower.starts_with("usb") || lower.starts_with("rndis") || lower.starts_with("enx") {
        return true;
    }
    // Predictable Linux systemd naming for USB network adapters (e.g. enp2s0f0u2)
    if let Some(rest) = lower.strip_prefix("enp") {
        if let Some(u_idx) = rest.find('u') {
            return rest[u_idx + 1..]
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_digit());
        }
    }
    false
}

pub fn is_usb_driver_name(driver: &str) -> bool {
    matches!(
        driver,
        "rndis_host" | "cdc_ether" | "cdc_ncm" | "cdc_mbim" | "ipheth"
    )
}

#[cfg(target_os = "linux")]
fn inspect_linux_iface(iface: &str) -> (bool, String) {
    let dev_link = format!("/sys/class/net/{iface}/device");
    let dev_path = std::fs::canonicalize(&dev_link)
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();

    let driver_link = format!("/sys/class/net/{iface}/device/driver");
    let driver = std::fs::canonicalize(&driver_link)
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string()))
        .unwrap_or_else(|| "usb-net".to_string());

    let is_usb =
        dev_path.contains("/usb") || is_usb_driver_name(&driver) || is_usb_iface_name(iface);

    (is_usb, driver)
}

#[cfg(target_os = "linux")]
fn check_linux_ufw_for_iface(iface: &str) -> (bool, Option<String>) {
    let ufw_enabled = std::fs::read_to_string("/etc/ufw/ufw.conf")
        .map(|c| c.lines().any(|l| l.trim() == "ENABLED=yes"))
        .unwrap_or(false);
    if !ufw_enabled {
        return (true, None);
    }
    let rules = std::fs::read_to_string("/etc/ufw/user.rules").unwrap_or_default();
    let iface_rule = format!("in_{iface}");
    let allowed = rules.contains(&iface_rule)
        || (rules.contains("59420") && rules.contains("59421") && !rules.contains("192.168."));
    if allowed {
        (true, None)
    } else {
        (
            false,
            Some(format!("sudo ufw allow in on {iface} && sudo ufw reload")),
        )
    }
}

pub fn detect_usb_tether_interfaces() -> Vec<UsbTetherInterface> {
    let Ok(ifaces) = local_ip_address::list_afinet_netifas() else {
        return Vec::new();
    };

    let mut out = Vec::new();
    for (name, ip) in ifaces {
        if !ip.is_ipv4() || ip.is_loopback() {
            continue;
        }
        let ip_str = ip.to_string();

        #[cfg(target_os = "linux")]
        {
            let (is_usb, driver) = inspect_linux_iface(&name);
            // Skip common Wi-Fi USB dongles (e.g. wlan0, wlp*)
            if name.starts_with("wl") || !is_usb {
                continue;
            }
            let (firewall_allowed, firewall_command) = check_linux_ufw_for_iface(&name);
            out.push(UsbTetherInterface {
                interface: name,
                ip: ip_str,
                driver,
                firewall_allowed,
                firewall_command,
            });
        }

        #[cfg(not(target_os = "linux"))]
        {
            if is_usb_iface_name(&name) || ip_str.starts_with("192.168.42.") {
                out.push(UsbTetherInterface {
                    interface: name,
                    ip: ip_str,
                    driver: "rndis/usb".into(),
                    firewall_allowed: true,
                    firewall_command: None,
                });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{is_usb_driver_name, is_usb_iface_name};

    #[test]
    fn classifies_usb_interfaces_and_drivers() {
        assert!(is_usb_iface_name("enp2s0f0u2"));
        assert!(is_usb_iface_name("usb0"));
        assert!(is_usb_iface_name("enx8ea2c48f350a"));
        assert!(is_usb_iface_name("rndis0"));
        assert!(!is_usb_iface_name("wlan0"));
        assert!(!is_usb_iface_name("enp4s0"));
        assert!(!is_usb_iface_name("tailscale0"));

        assert!(is_usb_driver_name("rndis_host"));
        assert!(is_usb_driver_name("cdc_ether"));
        assert!(is_usb_driver_name("cdc_ncm"));
        assert!(!is_usb_driver_name("r8169"));
    }
}

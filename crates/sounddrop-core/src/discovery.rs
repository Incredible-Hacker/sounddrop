use std::collections::HashMap;

use mdns_sd::{ServiceDaemon, ServiceInfo};
use sounddrop_protocol::MDNS_SERVICE_TYPE;

use crate::CoreError;

pub struct MdnsAdvertiser {
    daemon: ServiceDaemon,
    fullname: String,
}

impl MdnsAdvertiser {
    pub fn start(
        instance_name: &str,
        port: u16,
        fingerprint: &str,
        host_ip: &str,
        usb_ready: bool,
    ) -> Result<Self, CoreError> {
        let daemon = ServiceDaemon::new()
            .map_err(|e| CoreError::Discovery(format!("mdns daemon init failed: {e}")))?;

        let short_fp: String = fingerprint.chars().take(12).collect();
        let host_label = format!(
            "{}.local.",
            instance_name
                .to_lowercase()
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() || c == '-' {
                    c
                } else {
                    '-'
                })
                .collect::<String>()
        );

        let mut props = HashMap::new();
        props.insert("v".to_string(), "1".to_string());
        props.insert("fp".to_string(), short_fp);
        props.insert("host".to_string(), instance_name.to_string());
        props.insert(
            "usb".to_string(),
            if usb_ready { "1" } else { "0" }.to_string(),
        );

        let service = ServiceInfo::new(
            MDNS_SERVICE_TYPE,
            instance_name,
            &host_label,
            host_ip,
            port,
            Some(props),
        )
        .map_err(|e| CoreError::Discovery(format!("mdns service info error: {e}")))?;

        let fullname = service.get_fullname().to_string();
        daemon
            .register(service)
            .map_err(|e| CoreError::Discovery(format!("mdns register failed: {e}")))?;

        Ok(Self { daemon, fullname })
    }
}

impl Drop for MdnsAdvertiser {
    fn drop(&mut self) {
        let _ = self.daemon.unregister(&self.fullname);
        let _ = self.daemon.shutdown();
    }
}

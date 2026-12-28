use rand::Rng;
use serde::{Deserialize, Serialize};
use url::Url;

use crate::ProtocolError;

pub fn generate_pin() -> String {
    let num: u32 = rand::thread_rng().gen_range(0..1_000_000);
    format!("{num:06}")
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairingUri {
    pub version: u8,
    pub name: String,
    pub ip: String,
    pub port: u16,
    pub fingerprint: String,
    pub pin: String,
}

impl PairingUri {
    pub fn to_uri_string(&self) -> String {
        let mut url = Url::parse("sounddrop://pair").expect("valid base url");
        url.query_pairs_mut()
            .append_pair("v", &self.version.to_string())
            .append_pair("name", &self.name)
            .append_pair("ip", &self.ip)
            .append_pair("port", &self.port.to_string())
            .append_pair("fp", &self.fingerprint)
            .append_pair("pin", &self.pin);
        url.to_string()
    }

    pub fn parse(raw: &str) -> Result<Self, ProtocolError> {
        let url =
            Url::parse(raw.trim()).map_err(|e| ProtocolError::InvalidPairingUri(e.to_string()))?;
        if url.scheme() != "sounddrop" {
            return Err(ProtocolError::InvalidPairingUri(format!(
                "unexpected scheme: {}",
                url.scheme()
            )));
        }
        if url.host_str() != Some("pair") {
            return Err(ProtocolError::InvalidPairingUri(
                "expected host 'pair'".into(),
            ));
        }

        let mut version = 1u8;
        let mut name = None;
        let mut ip = None;
        let mut port = None;
        let mut fingerprint = None;
        let mut pin = None;

        for (k, v) in url.query_pairs() {
            match k.as_ref() {
                "v" => {
                    version = v
                        .parse()
                        .map_err(|_| ProtocolError::InvalidPairingUri("invalid version".into()))?;
                }
                "name" => name = Some(v.into_owned()),
                "ip" => ip = Some(v.into_owned()),
                "port" => {
                    port =
                        Some(v.parse().map_err(|_| {
                            ProtocolError::InvalidPairingUri("invalid port".into())
                        })?);
                }
                "fp" => fingerprint = Some(v.into_owned()),
                "pin" => pin = Some(v.into_owned()),
                _ => {}
            }
        }

        Ok(Self {
            version,
            name: name.ok_or_else(|| ProtocolError::InvalidPairingUri("missing name".into()))?,
            ip: ip.ok_or_else(|| ProtocolError::InvalidPairingUri("missing ip".into()))?,
            port: port.ok_or_else(|| ProtocolError::InvalidPairingUri("missing port".into()))?,
            fingerprint: fingerprint
                .ok_or_else(|| ProtocolError::InvalidPairingUri("missing fp".into()))?,
            pin: pin.ok_or_else(|| ProtocolError::InvalidPairingUri("missing pin".into()))?,
        })
    }
}

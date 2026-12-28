use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crossbeam_queue::ArrayQueue;
use parking_lot::{Mutex, RwLock};
use rand::Rng;
use serde::{Deserialize, Serialize};
use sounddrop_audio::{
    activate_phone_only_routing, ensure_virtual_mic, ensure_virtual_speaker, list_audio_devices,
    open_capture_stream, open_virtual_mic_playback, opus_available, restore_audio_routing,
    AudioDecoder, AudioEncoder, AudioLevels, DeviceKind, LevelMeter,
};
use sounddrop_protocol::{
    compute_identity_fingerprint, decode_media_packet, derive_session_keys, encode_media_packet,
    generate_pin, read_control_frame, verify_pin_proof, write_control_frame, Codec, ControlCommand,
    ControlMessage, EphemeralKeypair, HelloPayload, PacketFlags, PacketHeader,
    PairChallengePayload, PairingUri, PongPayload, SessionCipher, SessionReadyPayload,
    StreamDirection, TelemetryReport, TransportMode, DEFAULT_CONTROL_PORT, DEFAULT_MEDIA_UDP_PORT,
    DEFAULT_USB_MEDIA_TCP_PORT, PROTOCOL_VERSION,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream, UdpSocket};
use tokio::sync::{broadcast, watch};
use tracing::{debug, info, warn};

use crate::adb::{list_adb_devices, setup_adb_reverse, AdbDevice};
use crate::discovery::MdnsAdvertiser;
use crate::doctor::detect_local_ips;
use crate::usb_tether::{detect_usb_tether_interfaces, UsbTetherInterface};
use crate::CoreError;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineConfig {
    pub control_port: u16,
    pub media_udp_port: u16,
    pub usb_media_tcp_port: u16,
    pub device_id: Option<String>,
    pub codec: Codec,
    pub frame_ms: u16,
    pub bitrate_kbps: u32,
    pub enable_virtual_mic: bool,
    pub enable_mdns: bool,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            control_port: DEFAULT_CONTROL_PORT,
            media_udp_port: DEFAULT_MEDIA_UDP_PORT,
            usb_media_tcp_port: DEFAULT_USB_MEDIA_TCP_PORT,
            device_id: None,
            codec: if opus_available() {
                Codec::Opus
            } else {
                Codec::Pcm16
            },
            frame_ms: 10,
            bitrate_kbps: 192,
            enable_virtual_mic: false,
            enable_mdns: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PairingInfo {
    pub host_name: String,
    pub ip: String,
    pub control_port: u16,
    pub fingerprint: String,
    pub pin: String,
    pub uri: String,
    #[serde(default)]
    pub usb_tether_ip: Option<String>,
    #[serde(default)]
    pub usb_tether_uri: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PeerInfo {
    pub session_id: u32,
    pub device_name: String,
    pub os: String,
    pub addr: String,
    pub transport: TransportMode,
    pub codec: Codec,
    pub frame_ms: u16,
    pub direction: StreamDirection,
    pub rtt_ms: f32,
    pub jitter_ms: f32,
    pub packet_loss_pct: f32,
    pub buffer_ms: f32,
    pub underruns: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TelemetrySnapshot {
    pub active_peers: usize,
    pub rtt_ms: f32,
    pub jitter_ms: f32,
    pub packet_loss_pct: f32,
    pub buffer_ms: f32,
    pub bitrate_kbps: f32,
    pub packets_sent: u64,
    pub bytes_sent: u64,
    pub underruns: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineStatus {
    pub running: bool,
    pub config: EngineConfig,
    pub pairing: PairingInfo,
    pub peers: Vec<PeerInfo>,
    pub adb_devices: Vec<AdbDevice>,
    #[serde(default)]
    pub usb_tether_interfaces: Vec<UsbTetherInterface>,
    pub virtual_speaker_active: bool,
    pub virtual_mic_active: bool,
    pub muted: bool,
    pub volume: f32,
    pub opus_supported: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "event", content = "data", rename_all = "snake_case")]
pub enum EngineEvent {
    Telemetry(TelemetrySnapshot),
    Levels(AudioLevels),
    PeersChanged(Vec<PeerInfo>),
    AdbChanged(Vec<AdbDevice>),
    UsbTetherChanged(Vec<UsbTetherInterface>),
    PairingChanged(PairingInfo),
    StatusChanged { running: bool },
    Error(String),
}

struct ActiveSession {
    info: PeerInfo,
    cipher: Arc<SessionCipher>,
    udp_target: Option<SocketAddr>,
    usb_tx: Option<Arc<ArrayQueue<Vec<u8>>>>,
    seq: AtomicU32,
    alive: Arc<AtomicBool>,
}

struct SharedState {
    config: RwLock<EngineConfig>,
    pin: RwLock<String>,
    host_name: String,
    fingerprint: String,
    running: AtomicBool,
    muted: AtomicBool,
    volume_bits: AtomicU32,
    virtual_speaker_active: AtomicBool,
    virtual_mic_active: AtomicBool,
    previous_default_sink: RwLock<Option<String>>,
    sessions: RwLock<HashMap<u32, Arc<ActiveSession>>>,
    packets_sent: AtomicU64,
    bytes_sent: AtomicU64,
    start_instant: Instant,
    events: broadcast::Sender<EngineEvent>,
}

impl SharedState {
    fn volume(&self) -> f32 {
        f32::from_bits(self.volume_bits.load(Ordering::Relaxed))
    }

    fn set_volume(&self, v: f32) {
        let clamped = v.clamp(0.0, 1.5);
        self.volume_bits.store(clamped.to_bits(), Ordering::Relaxed);
    }

    fn pairing_info(&self) -> PairingInfo {
        let cfg = self.config.read().clone();
        let ip = detect_local_ips()
            .into_iter()
            .next()
            .unwrap_or_else(|| "127.0.0.1".into());
        let pin = self.pin.read().clone();
        let uri = PairingUri {
            version: PROTOCOL_VERSION,
            name: self.host_name.clone(),
            ip: ip.clone(),
            port: cfg.control_port,
            fingerprint: self.fingerprint.clone(),
            pin: pin.clone(),
        }
        .to_uri_string();
        let usb_ifaces = detect_usb_tether_interfaces();
        let usb_tether_ip = usb_ifaces.first().map(|u| u.ip.clone());
        let usb_tether_uri = usb_tether_ip.as_ref().map(|uip| {
            PairingUri {
                version: PROTOCOL_VERSION,
                name: self.host_name.clone(),
                ip: uip.clone(),
                port: cfg.control_port,
                fingerprint: self.fingerprint.clone(),
                pin: pin.clone(),
            }
            .to_uri_string()
        });
        PairingInfo {
            host_name: self.host_name.clone(),
            ip,
            control_port: cfg.control_port,
            fingerprint: self.fingerprint.clone(),
            pin,
            uri,
            usb_tether_ip,
            usb_tether_uri,
        }
    }

    fn peers_snapshot(&self) -> Vec<PeerInfo> {
        self.sessions
            .read()
            .values()
            .map(|s| s.info.clone())
            .collect()
    }

    fn broadcast_peers(&self) {
        let _ = self
            .events
            .send(EngineEvent::PeersChanged(self.peers_snapshot()));
    }
}

pub struct SoundDropEngine {
    shared: Arc<SharedState>,
    stop_tx: Mutex<Option<watch::Sender<bool>>>,
    mdns: Mutex<Option<MdnsAdvertiser>>,
}

impl SoundDropEngine {
    pub fn new(config: EngineConfig) -> Self {
        let (events, _) = broadcast::channel(128);
        let identity = EphemeralKeypair::generate();
        let fingerprint = compute_identity_fingerprint(&identity.public_bytes());
        let host_name = hostname::get()
            .ok()
            .and_then(|s| s.into_string().ok())
            .unwrap_or_else(|| "SoundDrop-PC".into());
        let initial_vol = 1.0f32;

        Self {
            shared: Arc::new(SharedState {
                config: RwLock::new(config),
                pin: RwLock::new(generate_pin()),
                host_name,
                fingerprint,
                running: AtomicBool::new(false),
                muted: AtomicBool::new(false),
                volume_bits: AtomicU32::new(initial_vol.to_bits()),
                virtual_speaker_active: AtomicBool::new(false),
                virtual_mic_active: AtomicBool::new(false),
                previous_default_sink: RwLock::new(None),
                sessions: RwLock::new(HashMap::new()),
                packets_sent: AtomicU64::new(0),
                bytes_sent: AtomicU64::new(0),
                start_instant: Instant::now(),
                events,
            }),
            stop_tx: Mutex::new(None),
            mdns: Mutex::new(None),
        }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<EngineEvent> {
        self.shared.events.subscribe()
    }

    pub fn pairing_info(&self) -> PairingInfo {
        self.shared.pairing_info()
    }

    pub fn regenerate_pin(&self) -> PairingInfo {
        *self.shared.pin.write() = generate_pin();
        let info = self.shared.pairing_info();
        let _ = self
            .shared
            .events
            .send(EngineEvent::PairingChanged(info.clone()));
        info
    }

    pub fn status(&self) -> EngineStatus {
        let adb_devices = list_adb_devices().unwrap_or_default();
        let usb_tether_interfaces = detect_usb_tether_interfaces();
        EngineStatus {
            running: self.shared.running.load(Ordering::Relaxed),
            config: self.shared.config.read().clone(),
            pairing: self.shared.pairing_info(),
            peers: self.shared.peers_snapshot(),
            adb_devices,
            usb_tether_interfaces,
            virtual_speaker_active: self.shared.virtual_speaker_active.load(Ordering::Relaxed),
            virtual_mic_active: self.shared.virtual_mic_active.load(Ordering::Relaxed),
            muted: self.shared.muted.load(Ordering::Relaxed),
            volume: self.shared.volume(),
            opus_supported: opus_available(),
        }
    }

    pub fn set_volume(&self, volume: f32) {
        self.shared.set_volume(volume);
    }

    pub fn set_mute(&self, mute: bool) {
        self.shared.muted.store(mute, Ordering::Relaxed);
    }

    pub fn update_config(&self, config: EngineConfig) {
        let is_phone_only = config.device_id.as_deref() == Some("sounddrop_speaker.monitor");
        let was_phone_only = self.shared.virtual_speaker_active.load(Ordering::Relaxed);

        if is_phone_only && !was_phone_only {
            if let Ok(prev) = activate_phone_only_routing() {
                if prev.is_some() {
                    *self.shared.previous_default_sink.write() = prev;
                }
                self.shared
                    .virtual_speaker_active
                    .store(true, Ordering::Relaxed);
            }
        } else if !is_phone_only && was_phone_only {
            self.restore_previous_sink();
        }

        *self.shared.config.write() = config;
    }

    pub fn enable_virtual_speaker(&self) -> Result<String, CoreError> {
        let source_id = ensure_virtual_speaker()?;
        let prev = activate_phone_only_routing()?;
        if prev.is_some() && self.shared.previous_default_sink.read().is_none() {
            *self.shared.previous_default_sink.write() = prev;
        }
        self.shared
            .virtual_speaker_active
            .store(true, Ordering::Relaxed);
        self.shared.config.write().device_id = Some(source_id.clone());
        Ok(source_id)
    }

    fn restore_previous_sink(&self) {
        if let Some(prev) = self.shared.previous_default_sink.write().take() {
            if let Err(e) = restore_audio_routing(&prev) {
                warn!("failed to restore default sink {prev}: {e}");
            }
        }
        self.shared
            .virtual_speaker_active
            .store(false, Ordering::Relaxed);
    }

    pub fn enable_virtual_mic(&self) -> Result<String, CoreError> {
        let source_id = ensure_virtual_mic()?;
        self.shared
            .virtual_mic_active
            .store(true, Ordering::Relaxed);
        self.shared.config.write().enable_virtual_mic = true;
        Ok(source_id)
    }

    pub fn setup_usb_adb(&self, serial: Option<&str>) -> Result<Vec<String>, CoreError> {
        let cfg = self.shared.config.read().clone();
        let res = setup_adb_reverse(serial, cfg.control_port, cfg.usb_media_tcp_port)?;
        let devs = list_adb_devices().unwrap_or_default();
        let _ = self.shared.events.send(EngineEvent::AdbChanged(devs));
        Ok(res)
    }

    pub async fn start(&self) -> Result<(), CoreError> {
        if self.shared.running.swap(true, Ordering::SeqCst) {
            return Err(CoreError::AlreadyRunning);
        }

        let cfg = self.shared.config.read().clone();
        let ctrl_addr = SocketAddr::from(([0, 0, 0, 0], cfg.control_port));
        let udp_addr = SocketAddr::from(([0, 0, 0, 0], cfg.media_udp_port));
        let usb_addr = SocketAddr::from(([127, 0, 0, 1], cfg.usb_media_tcp_port));

        let ctrl_listener = TcpListener::bind(ctrl_addr).await.inspect_err(|_| {
            self.shared.running.store(false, Ordering::SeqCst);
        })?;
        let udp_socket = Arc::new(UdpSocket::bind(udp_addr).await.inspect_err(|_| {
            self.shared.running.store(false, Ordering::SeqCst);
        })?);
        let usb_listener = TcpListener::bind(usb_addr).await.inspect_err(|_| {
            self.shared.running.store(false, Ordering::SeqCst);
        })?;

        let actual_ctrl_port = ctrl_listener.local_addr()?.port();
        let actual_udp_port = udp_socket.local_addr()?.port();
        let actual_usb_port = usb_listener.local_addr()?.port();

        {
            let mut w = self.shared.config.write();
            w.control_port = actual_ctrl_port;
            w.media_udp_port = actual_udp_port;
            w.usb_media_tcp_port = actual_usb_port;
        }

        if cfg.enable_mdns {
            let ip = detect_local_ips()
                .into_iter()
                .next()
                .unwrap_or_else(|| "127.0.0.1".into());
            match MdnsAdvertiser::start(
                &self.shared.host_name,
                actual_ctrl_port,
                &self.shared.fingerprint,
                &ip,
                true,
            ) {
                Ok(adv) => *self.mdns.lock() = Some(adv),
                Err(e) => warn!("mDNS advertiser skipped: {e}"),
            }
        }

        let (stop_tx, stop_rx) = watch::channel(false);
        *self.stop_tx.lock() = Some(stop_tx);
        let _ = self
            .shared
            .events
            .send(EngineEvent::StatusChanged { running: true });

        // 1. Control TCP accept loop
        {
            let shared = self.shared.clone();
            let udp_port = actual_udp_port;
            let usb_port = actual_usb_port;
            let mut rx = stop_rx.clone();
            tokio::spawn(async move {
                loop {
                    tokio::select! {
                        _ = rx.changed() => break,
                        accept_res = ctrl_listener.accept() => {
                            match accept_res {
                                Ok((stream, addr)) => {
                                    let _ = stream.set_nodelay(true);
                                    let s = shared.clone();
                                    tokio::spawn(async move {
                                        if let Err(e) = handle_control_client(stream, addr, s, udp_port, usb_port).await {
                                            debug!("control session {addr} ended: {e}");
                                        }
                                    });
                                }
                                Err(e) => {
                                    warn!("control accept error: {e}");
                                }
                            }
                        }
                    }
                }
            });
        }

        // 2. USB-TCP media listener (receives session_id u32 BE, then streams framed SDP/1 packets)
        {
            let shared = self.shared.clone();
            let mut rx = stop_rx.clone();
            tokio::spawn(async move {
                loop {
                    tokio::select! {
                        _ = rx.changed() => break,
                        accept_res = usb_listener.accept() => {
                            match accept_res {
                                Ok((stream, addr)) => {
                                    let _ = stream.set_nodelay(true);
                                    let s = shared.clone();
                                    tokio::spawn(async move {
                                        if let Err(e) = handle_usb_media_stream(stream, s).await {
                                            debug!("usb media stream {addr} ended: {e}");
                                        }
                                    });
                                }
                                Err(e) => warn!("usb media accept error: {e}"),
                            }
                        }
                    }
                }
            });
        }

        // 3. UDP receive loop (for Phone -> PC virtual mic audio packets)
        {
            let shared = self.shared.clone();
            let sock = udp_socket.clone();
            let mut rx = stop_rx.clone();
            tokio::spawn(async move {
                let mut buf = vec![0u8; 4096];
                let mut mic_playback = None;
                let mut decoder: Option<AudioDecoder> = None;
                let mut decoder_key: Option<(Codec, u16)> = None;
                loop {
                    tokio::select! {
                        _ = rx.changed() => break,
                        recv_res = sock.recv_from(&mut buf) => {
                            let Ok((n, _from)) = recv_res else { continue; };
                            if n < 20 { continue; }
                            let raw = &buf[..n];
                            let Ok(hdr) = PacketHeader::decode(raw) else { continue; };
                            if !hdr.flags.contains(PacketFlags::DIR_PHONE_TO_PC) {
                                continue;
                            }
                            let cipher = shared.sessions.read().get(&hdr.session_id).map(|s| s.cipher.clone());
                            let Some(cipher) = cipher else { continue; };
                            let Ok((dec_hdr, payload)) = decode_media_packet(raw, Some(&cipher)) else {
                                continue;
                            };
                            if !shared.config.read().enable_virtual_mic {
                                continue;
                            }
                            if mic_playback.is_none() {
                                match open_virtual_mic_playback(48_000, 2, 10) {
                                    Ok(p) => mic_playback = Some(p),
                                    Err(e) => {
                                        warn!("virtual mic playback open failed: {e}");
                                        continue;
                                    }
                                }
                            }
                            if decoder_key != Some((dec_hdr.codec, 10)) {
                                decoder = AudioDecoder::new(dec_hdr.codec, 48_000, 2, 10).ok();
                                decoder_key = Some((dec_hdr.codec, 10));
                            }
                            if let (Some(dec), Some(pb)) = (decoder.as_mut(), mic_playback.as_mut()) {
                                if let Ok(pcm) = dec.decode(Some(&payload)) {
                                    let _ = pb.write_frame(&pcm);
                                }
                            }
                        }
                    }
                }
            });
        }

        // 4. Audio capture & media fanout thread
        {
            let shared = self.shared.clone();
            let sock = udp_socket.clone();
            let rx = stop_rx.clone();
            std::thread::Builder::new()
                .name("sounddrop-capture".into())
                .spawn(move || {
                    capture_loop(shared, sock, rx);
                })?;
        }

        // 5. Telemetry & ADB poll task
        {
            let shared = self.shared.clone();
            let mut rx = stop_rx;
            tokio::spawn(async move {
                let mut tick = tokio::time::interval(Duration::from_millis(500));
                let mut prev_bytes = 0u64;
                let mut prev_time = Instant::now();
                let mut adb_counter = 0u32;
                loop {
                    tokio::select! {
                        _ = rx.changed() => break,
                        _ = tick.tick() => {
                            let now = Instant::now();
                            let dt = now.duration_since(prev_time).as_secs_f32().max(0.05);
                            let total_bytes = shared.bytes_sent.load(Ordering::Relaxed);
                            let bitrate_kbps = ((total_bytes.saturating_sub(prev_bytes) * 8) as f32 / dt) / 1000.0;
                            prev_bytes = total_bytes;
                            prev_time = now;

                            let peers = shared.peers_snapshot();
                            let (rtt, jitter, loss, buf, underruns) = if let Some(p) = peers.first() {
                                (p.rtt_ms, p.jitter_ms, p.packet_loss_pct, p.buffer_ms, p.underruns)
                            } else {
                                (0.0, 0.0, 0.0, 0.0, 0)
                            };
                            let _ = shared.events.send(EngineEvent::Telemetry(TelemetrySnapshot {
                                active_peers: peers.len(),
                                rtt_ms: rtt,
                                jitter_ms: jitter,
                                packet_loss_pct: loss,
                                buffer_ms: buf,
                                bitrate_kbps,
                                packets_sent: shared.packets_sent.load(Ordering::Relaxed),
                                bytes_sent: total_bytes,
                                underruns,
                            }));

                            adb_counter += 1;
                            if adb_counter.is_multiple_of(6) {
                                if let Ok(devs) = list_adb_devices() {
                                    let _ = shared.events.send(EngineEvent::AdbChanged(devs));
                                }
                                let usb_devs = detect_usb_tether_interfaces();
                                let _ = shared.events.send(EngineEvent::UsbTetherChanged(usb_devs));
                            }
                        }
                    }
                }
            });
        }

        info!(
            "SoundDrop server started (ctrl={actual_ctrl_port}, udp={actual_udp_port}, usb_tcp={actual_usb_port})"
        );
        Ok(())
    }

    pub fn stop(&self) {
        if let Some(tx) = self.stop_tx.lock().take() {
            let _ = tx.send(true);
        }
        *self.mdns.lock() = None;
        for (_, session) in self.shared.sessions.write().drain() {
            session.alive.store(false, Ordering::Relaxed);
        }
        self.restore_previous_sink();
        self.shared.running.store(false, Ordering::SeqCst);
        self.shared.broadcast_peers();
        let _ = self
            .shared
            .events
            .send(EngineEvent::StatusChanged { running: false });
    }
}

impl Drop for SoundDropEngine {
    fn drop(&mut self) {
        self.stop();
    }
}

async fn handle_control_client(
    mut stream: TcpStream,
    addr: SocketAddr,
    shared: Arc<SharedState>,
    server_udp_port: u16,
    server_usb_port: u16,
) -> Result<(), CoreError> {
    let client_hello = match read_control_frame(&mut stream).await? {
        ControlMessage::Hello(h) => h,
        _ => {
            write_control_frame(
                &mut stream,
                &ControlMessage::Error {
                    code: "expected_hello".into(),
                    message: "Expected hello message".into(),
                },
            )
            .await?;
            return Ok(());
        }
    };

    let server_kp = EphemeralKeypair::generate();
    let server_pub = server_kp.public_bytes();
    let client_pub =
        sounddrop_protocol::crypto::decode_public_key_hex(&client_hello.public_key_hex)?;
    let shared_secret = server_kp.diffie_hellman(&client_pub);

    let server_hello = HelloPayload {
        protocol_version: PROTOCOL_VERSION,
        app_version: env!("CARGO_PKG_VERSION").into(),
        device_name: shared.host_name.clone(),
        os: std::env::consts::OS.into(),
        public_key_hex: server_kp.public_hex(),
        fingerprint: shared.fingerprint.clone(),
        supports_opus: opus_available(),
    };
    write_control_frame(&mut stream, &ControlMessage::Hello(server_hello)).await?;

    let pair_resp = match read_control_frame(&mut stream).await? {
        ControlMessage::PairResponse(p) => p,
        _ => return Ok(()),
    };

    let expected_pin = shared.pin.read().clone();
    let ok = verify_pin_proof(
        &shared_secret,
        &expected_pin,
        &client_pub,
        &server_pub,
        &pair_resp.pin_proof_hex,
    );
    write_control_frame(
        &mut stream,
        &ControlMessage::PairChallenge(PairChallengePayload {
            accepted: ok,
            message: if ok {
                None
            } else {
                Some("Invalid pairing PIN".into())
            },
        }),
    )
    .await?;
    if !ok {
        return Ok(());
    }

    let mut req_cfg = match read_control_frame(&mut stream).await? {
        ControlMessage::SessionConfig(c) => c,
        _ => return Ok(()),
    };

    // Negotiate codec gracefully if one side lacks Opus.
    if req_cfg.codec == Codec::Opus && (!opus_available() || !client_hello.supports_opus) {
        req_cfg.codec = Codec::Pcm16;
    }
    req_cfg.sample_rate = 48_000;
    req_cfg.channels = 2;
    if !matches!(req_cfg.frame_ms, 5 | 10 | 20) {
        req_cfg.frame_ms = 10;
    }

    let keys = derive_session_keys(&shared_secret, &client_pub, &server_pub)?;
    let cipher = Arc::new(SessionCipher::new(&keys));
    let session_id: u32 = rand::thread_rng().gen_range(1..u32::MAX);

    let udp_target = if req_cfg.transport == TransportMode::Udp {
        let port = req_cfg.client_udp_port.unwrap_or(server_udp_port);
        Some(SocketAddr::new(addr.ip(), port))
    } else {
        None
    };

    let usb_tx = if req_cfg.transport == TransportMode::UsbTcp {
        Some(Arc::new(ArrayQueue::new(32)))
    } else {
        None
    };

    let peer_info = PeerInfo {
        session_id,
        device_name: client_hello.device_name.clone(),
        os: client_hello.os.clone(),
        addr: addr.ip().to_string(),
        transport: req_cfg.transport,
        codec: req_cfg.codec,
        frame_ms: req_cfg.frame_ms,
        direction: req_cfg.direction,
        rtt_ms: 0.0,
        jitter_ms: 0.0,
        packet_loss_pct: 0.0,
        buffer_ms: 0.0,
        underruns: 0,
    };

    let session = Arc::new(ActiveSession {
        info: peer_info,
        cipher,
        udp_target,
        usb_tx,
        seq: AtomicU32::new(0),
        alive: Arc::new(AtomicBool::new(true)),
    });

    shared.sessions.write().insert(session_id, session.clone());
    shared.broadcast_peers();

    write_control_frame(
        &mut stream,
        &ControlMessage::SessionReady(SessionReadyPayload {
            session_id,
            config: req_cfg,
            server_udp_port,
            server_usb_tcp_port: server_usb_port,
        }),
    )
    .await?;

    while session.alive.load(Ordering::Relaxed) {
        match read_control_frame(&mut stream).await {
            Ok(ControlMessage::Ping(p)) => {
                let _ = write_control_frame(
                    &mut stream,
                    &ControlMessage::Pong(PongPayload { t_us: p.t_us }),
                )
                .await;
            }
            Ok(ControlMessage::TelemetryReport(t)) => {
                update_peer_telemetry(&shared, session_id, t);
            }
            Ok(ControlMessage::ControlCommand(ControlCommand {
                volume,
                mute,
                disconnect,
            })) => {
                if let Some(v) = volume {
                    shared.set_volume(v);
                }
                if let Some(m) = mute {
                    shared.muted.store(m, Ordering::Relaxed);
                }
                if disconnect {
                    break;
                }
            }
            Ok(_) => {}
            Err(_) => break,
        }
    }

    session.alive.store(false, Ordering::Relaxed);
    shared.sessions.write().remove(&session_id);
    shared.broadcast_peers();
    Ok(())
}

fn update_peer_telemetry(shared: &SharedState, session_id: u32, t: TelemetryReport) {
    let mut map = shared.sessions.write();
    if let Some(existing) = map.get(&session_id) {
        let mut info = existing.info.clone();
        info.buffer_ms = t.buffer_ms;
        info.jitter_ms = t.jitter_ms;
        info.packet_loss_pct = t.packet_loss_pct;
        info.underruns = t.underruns;
        if t.rtt_ms > 0.0 {
            info.rtt_ms = t.rtt_ms;
        }
        let updated = Arc::new(ActiveSession {
            info,
            cipher: existing.cipher.clone(),
            udp_target: existing.udp_target,
            usb_tx: existing.usb_tx.clone(),
            seq: AtomicU32::new(existing.seq.load(Ordering::Relaxed)),
            alive: existing.alive.clone(),
        });
        map.insert(session_id, updated);
    }
}

async fn handle_usb_media_stream(
    mut stream: TcpStream,
    shared: Arc<SharedState>,
) -> Result<(), CoreError> {
    let mut id_buf = [0u8; 4];
    stream.read_exact(&mut id_buf).await?;
    let session_id = u32::from_be_bytes(id_buf);

    let session = shared.sessions.read().get(&session_id).cloned();
    let Some(session) = session else {
        return Ok(());
    };
    let Some(queue) = session.usb_tx.clone() else {
        return Ok(());
    };

    while session.alive.load(Ordering::Relaxed) {
        if let Some(pkt) = queue.pop() {
            let len = (pkt.len() as u16).to_be_bytes();
            if stream.write_all(&len).await.is_err() || stream.write_all(&pkt).await.is_err() {
                break;
            }
        } else {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    }
    Ok(())
}

fn capture_loop(
    shared: Arc<SharedState>,
    udp_socket: Arc<UdpSocket>,
    stop_rx: watch::Receiver<bool>,
) {
    let mut meter = LevelMeter::new();
    let mut active_device: Option<String> = None;
    let mut active_frame_ms: u16 = 10;
    let mut capture = None;
    let mut pcm_buf: Vec<i16> = Vec::new();
    let mut encoders: HashMap<(Codec, u16), AudioEncoder> = HashMap::new();

    while !*stop_rx.borrow() {
        let cfg = shared.config.read().clone();
        let target_device = cfg.device_id.clone().or_else(|| {
            list_audio_devices().ok().and_then(|devs| {
                devs.into_iter()
                    .find(|d| d.kind == DeviceKind::OutputMonitor && d.is_default)
                    .or_else(|| {
                        list_audio_devices().ok().and_then(|ds| {
                            ds.into_iter().find(|d| d.kind == DeviceKind::OutputMonitor)
                        })
                    })
                    .map(|d| d.id)
            })
        });

        let needs_reopen =
            capture.is_none() || active_device != target_device || active_frame_ms != cfg.frame_ms;

        if needs_reopen {
            capture = None;
            active_device = target_device.clone();
            active_frame_ms = cfg.frame_ms;
            let frame_samples = ((48_000u64 * cfg.frame_ms as u64) / 1000) as usize * 2;
            pcm_buf.resize(frame_samples, 0);

            match open_capture_stream(active_device.as_deref(), 48_000, 2, cfg.frame_ms) {
                Ok(s) => {
                    info!("Opened audio capture on {:?}", active_device);
                    capture = Some(s);
                }
                Err(e) => {
                    let _ = shared.events.send(EngineEvent::Error(format!(
                        "Audio capture unavailable ({e}); retrying..."
                    )));
                    std::thread::sleep(Duration::from_millis(500));
                    continue;
                }
            }
        }

        let Some(stream) = capture.as_mut() else {
            std::thread::sleep(Duration::from_millis(100));
            continue;
        };

        if let Err(e) = stream.read_frame(&mut pcm_buf) {
            warn!("Capture read error: {e}");
            capture = None;
            std::thread::sleep(Duration::from_millis(200));
            continue;
        }

        let vol = shared.volume();
        let muted = shared.muted.load(Ordering::Relaxed);
        if muted {
            pcm_buf.fill(0);
        } else if (vol - 1.0).abs() > 0.01 {
            for s in &mut pcm_buf {
                let scaled = (*s as f32 * vol).clamp(i16::MIN as f32, i16::MAX as f32);
                *s = scaled as i16;
            }
        }

        let levels = meter.compute_stereo_i16(&pcm_buf);
        let _ = shared.events.send(EngineEvent::Levels(levels));

        let sessions: Vec<Arc<ActiveSession>> = shared.sessions.read().values().cloned().collect();
        if sessions.is_empty() {
            continue;
        }

        let ts_us = shared.start_instant.elapsed().as_micros() as u64;
        for session in sessions {
            let key = (session.info.codec, session.info.frame_ms);
            let encoder = encoders.entry(key).or_insert_with(|| {
                AudioEncoder::new(key.0, 48_000, 2, key.1, cfg.bitrate_kbps).unwrap_or_else(|_| {
                    AudioEncoder::new(Codec::Pcm16, 48_000, 2, key.1, 192).unwrap()
                })
            });
            encoder.set_bitrate_kbps(cfg.bitrate_kbps);

            let Ok(encoded) = encoder.encode(&pcm_buf) else {
                continue;
            };
            let seq = session.seq.fetch_add(1, Ordering::Relaxed);
            let header = PacketHeader {
                version: PROTOCOL_VERSION,
                flags: if session.info.codec == Codec::Opus {
                    PacketFlags::FEC
                } else {
                    PacketFlags::NONE
                },
                codec: session.info.codec,
                session_id: session.info.session_id,
                seq,
                timestamp_us: ts_us,
            };
            let Ok(wire) = encode_media_packet(header, &encoded, Some(&session.cipher)) else {
                continue;
            };
            let wire_len = wire.len() as u64;

            if let Some(target) = session.udp_target {
                let _ = udp_socket.try_send_to(&wire, target);
                shared.packets_sent.fetch_add(1, Ordering::Relaxed);
                shared.bytes_sent.fetch_add(wire_len, Ordering::Relaxed);
            } else if let Some(q) = &session.usb_tx {
                let _ = q.push(wire);
                shared.packets_sent.fetch_add(1, Ordering::Relaxed);
                shared.bytes_sent.fetch_add(wire_len, Ordering::Relaxed);
            }
        }
    }
}

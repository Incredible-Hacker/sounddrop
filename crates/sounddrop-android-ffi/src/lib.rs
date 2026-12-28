use std::net::{SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use jni::objects::{JByteBuffer, JClass, JString};
use jni::sys::{jfloat, jint, jlong, jstring};
use jni::JNIEnv;
use parking_lot::Mutex;
use serde::Serialize;
use sounddrop_audio::{AdaptiveJitterBuffer, AudioDecoder, AudioEncoder, JitterConfig, PopResult};
use sounddrop_protocol::{
    compute_identity_fingerprint, compute_pin_proof, decode_media_packet, derive_session_keys,
    encode_media_packet, read_control_frame, write_control_frame, Codec, ControlMessage,
    EphemeralKeypair, HelloPayload, PacketFlags, PacketHeader, PairResponsePayload, PingPayload,
    SessionCipher, SessionConfig, StreamDirection, TelemetryReport, TransportMode,
    PROTOCOL_VERSION,
};
use tokio::io::AsyncReadExt;
use tokio::net::TcpStream;

#[derive(Debug, Clone, Serialize)]
struct TelemetryJson {
    connected: bool,
    state: String,
    transport: String,
    codec: String,
    rtt_ms: f32,
    jitter_ms: f32,
    packet_loss_pct: f32,
    buffer_ms: f32,
    target_ms: f32,
    underruns: u64,
    received_packets: u64,
}

struct SharedClientState {
    connected: AtomicBool,
    state: Mutex<String>,
    transport: Mutex<String>,
    codec: Mutex<String>,
    volume_bits: AtomicU32,
    rtt_ms_bits: AtomicU32,
    jitter_buf: Mutex<AdaptiveJitterBuffer>,
    decoder: Mutex<AudioDecoder>,
    mic_encoder: Mutex<AudioEncoder>,
    mic_udp: Mutex<Option<(UdpSocket, SocketAddr)>>,
    mic_cipher: Mutex<Option<Arc<SessionCipher>>>,
    session_id: AtomicU32,
    mic_seq: AtomicU32,
    started_at: Instant,
}

impl SharedClientState {
    fn new() -> Self {
        Self {
            connected: AtomicBool::new(false),
            state: Mutex::new("idle".into()),
            transport: Mutex::new("udp".into()),
            codec: Mutex::new("pcm16".into()),
            volume_bits: AtomicU32::new(1.0f32.to_bits()),
            rtt_ms_bits: AtomicU32::new(0.0f32.to_bits()),
            jitter_buf: Mutex::new(AdaptiveJitterBuffer::new(JitterConfig::low(10))),
            decoder: Mutex::new(AudioDecoder::new(Codec::Pcm16, 48_000, 2, 10).expect("pcm16 dec")),
            mic_encoder: Mutex::new(
                AudioEncoder::new(Codec::Pcm16, 48_000, 2, 10, 192).expect("pcm16 enc"),
            ),
            mic_udp: Mutex::new(None),
            mic_cipher: Mutex::new(None),
            session_id: AtomicU32::new(0),
            mic_seq: AtomicU32::new(0),
            started_at: Instant::now(),
        }
    }

    fn set_state(&self, s: &str) {
        *self.state.lock() = s.to_string();
    }

    fn telemetry(&self) -> TelemetryJson {
        let stats = self.jitter_buf.lock().stats();
        TelemetryJson {
            connected: self.connected.load(Ordering::Relaxed),
            state: self.state.lock().clone(),
            transport: self.transport.lock().clone(),
            codec: self.codec.lock().clone(),
            rtt_ms: f32::from_bits(self.rtt_ms_bits.load(Ordering::Relaxed)),
            jitter_ms: stats.jitter_ms,
            packet_loss_pct: stats.packet_loss_pct,
            buffer_ms: stats.buffer_ms,
            target_ms: stats.target_ms,
            underruns: stats.underruns,
            received_packets: stats.received_packets,
        }
    }
}

pub struct NativeClientHandle {
    state: Arc<SharedClientState>,
    stop_flag: Arc<AtomicBool>,
    runtime: tokio::runtime::Runtime,
}

impl NativeClientHandle {
    fn new() -> Self {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("tokio runtime");
        Self {
            state: Arc::new(SharedClientState::new()),
            stop_flag: Arc::new(AtomicBool::new(false)),
            runtime,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn connect(
        &self,
        host: String,
        control_port: u16,
        pin: String,
        transport_mode: i32,
        codec_mode: i32,
        frame_ms: u16,
        enable_mic: bool,
    ) -> i32 {
        self.disconnect();
        self.stop_flag.store(false, Ordering::SeqCst);
        self.state.jitter_buf.lock().reset();
        self.state.set_state("connecting");

        let transport = if transport_mode == 1 {
            TransportMode::UsbTcp
        } else {
            TransportMode::Udp
        };
        let requested_codec = if codec_mode == 0 {
            Codec::Opus
        } else {
            Codec::Pcm16
        };
        let direction = if enable_mic {
            StreamDirection::Bidirectional
        } else {
            StreamDirection::PcToPhone
        };

        *self.state.transport.lock() = match transport {
            TransportMode::Udp => "udp".into(),
            TransportMode::UsbTcp => "usb_tcp".into(),
        };

        let state = self.state.clone();
        let stop = self.stop_flag.clone();

        let res = self.runtime.block_on(async move {
            let mut ctrl = TcpStream::connect((host.as_str(), control_port))
                .await
                .map_err(|e| format!("tcp connect failed: {e}"))?;
            let _ = ctrl.set_nodelay(true);

            let kp = EphemeralKeypair::generate();
            let c_pub = kp.public_bytes();
            let fp = compute_identity_fingerprint(&c_pub);

            write_control_frame(
                &mut ctrl,
                &ControlMessage::Hello(HelloPayload {
                    protocol_version: PROTOCOL_VERSION,
                    app_version: env!("CARGO_PKG_VERSION").into(),
                    device_name: "SoundDrop Android".into(),
                    os: "android".into(),
                    public_key_hex: kp.public_hex(),
                    fingerprint: fp,
                    supports_opus: false,
                }),
            )
            .await
            .map_err(|e| e.to_string())?;

            let s_hello = match read_control_frame(&mut ctrl)
                .await
                .map_err(|e| e.to_string())?
            {
                ControlMessage::Hello(h) => h,
                _ => return Err("unexpected handshake response".into()),
            };

            let s_pub = sounddrop_protocol::crypto::decode_public_key_hex(&s_hello.public_key_hex)
                .map_err(|e| e.to_string())?;
            let secret = kp.diffie_hellman(&s_pub);
            let proof =
                compute_pin_proof(&secret, &pin, &c_pub, &s_pub).map_err(|e| e.to_string())?;

            write_control_frame(
                &mut ctrl,
                &ControlMessage::PairResponse(PairResponsePayload {
                    pin_proof_hex: proof,
                }),
            )
            .await
            .map_err(|e| e.to_string())?;

            match read_control_frame(&mut ctrl)
                .await
                .map_err(|e| e.to_string())?
            {
                ControlMessage::PairChallenge(c) if c.accepted => {}
                ControlMessage::PairChallenge(c) => {
                    return Err(c.message.unwrap_or_else(|| "PIN rejected".into()));
                }
                _ => return Err("unexpected pairing reply".into()),
            }

            // Prepare local UDP socket for LAN media reception
            let udp_sock = if transport == TransportMode::Udp {
                let s = UdpSocket::bind("0.0.0.0:0").map_err(|e| e.to_string())?;
                s.set_read_timeout(Some(Duration::from_millis(50))).ok();
                Some(s)
            } else {
                None
            };
            let local_udp_port = udp_sock
                .as_ref()
                .and_then(|s| s.local_addr().ok())
                .map(|a| a.port());

            write_control_frame(
                &mut ctrl,
                &ControlMessage::SessionConfig(SessionConfig {
                    sample_rate: 48_000,
                    channels: 2,
                    codec: requested_codec,
                    frame_ms,
                    bitrate_kbps: 192,
                    transport,
                    direction,
                    client_udp_port: local_udp_port,
                }),
            )
            .await
            .map_err(|e| e.to_string())?;

            let ready = match read_control_frame(&mut ctrl)
                .await
                .map_err(|e| e.to_string())?
            {
                ControlMessage::SessionReady(r) => r,
                _ => return Err("expected session_ready".into()),
            };

            let keys = derive_session_keys(&secret, &c_pub, &s_pub).map_err(|e| e.to_string())?;
            let cipher = Arc::new(SessionCipher::new(&keys));
            state.session_id.store(ready.session_id, Ordering::Relaxed);
            *state.mic_cipher.lock() = Some(cipher.clone());
            *state.codec.lock() = match ready.config.codec {
                Codec::Opus => "opus".into(),
                Codec::Pcm16 => "pcm16".into(),
            };
            *state.jitter_buf.lock() =
                AdaptiveJitterBuffer::new(JitterConfig::low(ready.config.frame_ms));
            *state.decoder.lock() =
                AudioDecoder::new(Codec::Pcm16, 48_000, 2, ready.config.frame_ms)
                    .map_err(|e| e.to_string())?;
            *state.mic_encoder.lock() =
                AudioEncoder::new(Codec::Pcm16, 48_000, 2, ready.config.frame_ms, 192)
                    .map_err(|e| e.to_string())?;

            if let Some(sock) = udp_sock {
                if let Ok(target) =
                    format!("{host}:{}", ready.server_udp_port).parse::<SocketAddr>()
                {
                    if let Ok(cloned) = sock.try_clone() {
                        *state.mic_udp.lock() = Some((cloned, target));
                    }
                }
                let st = state.clone();
                let sp = stop.clone();
                let ciph = cipher.clone();
                std::thread::spawn(move || {
                    let mut buf = vec![0u8; 4096];
                    while !sp.load(Ordering::Relaxed) {
                        match sock.recv_from(&mut buf) {
                            Ok((n, _)) if n >= 20 => {
                                if let Ok((hdr, payload)) =
                                    decode_media_packet(&buf[..n], Some(&ciph))
                                {
                                    st.jitter_buf
                                        .lock()
                                        .push(hdr.seq, hdr.timestamp_us, payload);
                                }
                            }
                            _ => {}
                        }
                    }
                });
            } else {
                // USB-TCP media stream via adb reverse
                let media_host = host.clone();
                let media_port = ready.server_usb_tcp_port;
                let session_id = ready.session_id;
                let st = state.clone();
                let sp = stop.clone();
                let ciph = cipher.clone();
                tokio::spawn(async move {
                    use tokio::io::AsyncWriteExt;
                    let Ok(mut stream) =
                        TcpStream::connect((media_host.as_str(), media_port)).await
                    else {
                        sp.store(true, Ordering::Relaxed);
                        return;
                    };
                    let _ = stream.set_nodelay(true);
                    if stream.write_all(&session_id.to_be_bytes()).await.is_err() {
                        return;
                    }
                    let mut len_buf = [0u8; 2];
                    let mut pkt_buf = vec![0u8; 4096];
                    while !sp.load(Ordering::Relaxed) {
                        if stream.read_exact(&mut len_buf).await.is_err() {
                            break;
                        }
                        let plen = u16::from_be_bytes(len_buf) as usize;
                        if plen > pkt_buf.len() {
                            pkt_buf.resize(plen, 0);
                        }
                        if stream.read_exact(&mut pkt_buf[..plen]).await.is_err() {
                            break;
                        }
                        if let Ok((hdr, payload)) =
                            decode_media_packet(&pkt_buf[..plen], Some(&ciph))
                        {
                            st.jitter_buf
                                .lock()
                                .push(hdr.seq, hdr.timestamp_us, payload);
                        }
                    }
                    st.connected.store(false, Ordering::Relaxed);
                    st.set_state("disconnected");
                });
            }

            state.connected.store(true, Ordering::SeqCst);
            state.set_state("streaming");

            // Control telemetry + live RTT ping/pong loop
            let st = state.clone();
            let sp = stop.clone();
            tokio::spawn(async move {
                let mut tick = tokio::time::interval(Duration::from_millis(500));
                while !sp.load(Ordering::Relaxed) {
                    tick.tick().await;
                    let ping_us = st.started_at.elapsed().as_micros() as u64;
                    let ping_msg = ControlMessage::Ping(PingPayload { t_us: ping_us });
                    if write_control_frame(&mut ctrl, &ping_msg).await.is_err() {
                        break;
                    }
                    if let Ok(Ok(ControlMessage::Pong(pong))) = tokio::time::timeout(
                        Duration::from_millis(300),
                        read_control_frame(&mut ctrl),
                    )
                    .await
                    {
                        let now_us = st.started_at.elapsed().as_micros() as u64;
                        let rtt_ms = (now_us.saturating_sub(pong.t_us) as f32) / 1000.0;
                        st.rtt_ms_bits.store(rtt_ms.to_bits(), Ordering::Relaxed);
                    }
                    let stats = st.jitter_buf.lock().stats();
                    let rtt_ms = f32::from_bits(st.rtt_ms_bits.load(Ordering::Relaxed));
                    let t_msg = ControlMessage::TelemetryReport(TelemetryReport {
                        buffer_ms: stats.buffer_ms,
                        packet_loss_pct: stats.packet_loss_pct,
                        jitter_ms: stats.jitter_ms,
                        underruns: stats.underruns,
                        rtt_ms,
                    });
                    if write_control_frame(&mut ctrl, &t_msg).await.is_err() {
                        break;
                    }
                }
                st.connected.store(false, Ordering::SeqCst);
                st.set_state("disconnected");
            });

            Ok::<(), String>(())
        });

        match res {
            Ok(()) => 0,
            Err(err) => {
                self.state.connected.store(false, Ordering::SeqCst);
                self.state.set_state(&format!("error: {err}"));
                -1
            }
        }
    }

    fn read_playback_pcm(&self, dst: &mut [u8]) -> usize {
        let pop = self.state.jitter_buf.lock().pop();
        let pcm = match pop {
            PopResult::Frame(bytes) => self.state.decoder.lock().decode(Some(&bytes)).ok(),
            PopResult::MissingPlc => self.state.decoder.lock().decode(None).ok(),
            PopResult::Buffering => return 0,
        };
        let Some(mut samples) = pcm else {
            return 0;
        };

        let vol = f32::from_bits(self.state.volume_bits.load(Ordering::Relaxed));
        if (vol - 1.0).abs() > 0.01 {
            for s in &mut samples {
                let scaled = (*s as f32 * vol).clamp(i16::MIN as f32, i16::MAX as f32);
                *s = scaled as i16;
            }
        }

        let max_samples = (dst.len() / 2).min(samples.len());
        for (i, &s) in samples.iter().take(max_samples).enumerate() {
            let b = s.to_le_bytes();
            dst[i * 2] = b[0];
            dst[i * 2 + 1] = b[1];
        }
        max_samples * 2
    }

    fn write_mic_pcm(&self, src: &[u8]) -> usize {
        if !self.state.connected.load(Ordering::Relaxed) {
            return 0;
        }
        let Some(cipher) = self.state.mic_cipher.lock().clone() else {
            return 0;
        };
        let guard = self.state.mic_udp.lock();
        let Some((sock, target)) = guard.as_ref() else {
            return 0;
        };

        let samples: Vec<i16> = src
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| i16::from_le_bytes(*c))
            .collect();
        let Ok(encoded) = self.state.mic_encoder.lock().encode(&samples) else {
            return 0;
        };
        let seq = self.state.mic_seq.fetch_add(1, Ordering::Relaxed);
        let hdr = PacketHeader {
            version: PROTOCOL_VERSION,
            flags: PacketFlags::DIR_PHONE_TO_PC,
            codec: Codec::Pcm16,
            session_id: self.state.session_id.load(Ordering::Relaxed),
            seq,
            timestamp_us: self.state.started_at.elapsed().as_micros() as u64,
        };
        if let Ok(wire) = encode_media_packet(hdr, &encoded, Some(&cipher)) {
            let _ = sock.send_to(&wire, target);
            wire.len()
        } else {
            0
        }
    }

    fn disconnect(&self) {
        self.stop_flag.store(true, Ordering::SeqCst);
        self.state.connected.store(false, Ordering::SeqCst);
        self.state.set_state("idle");
        *self.state.mic_udp.lock() = None;
        *self.state.mic_cipher.lock() = None;
    }
}

#[no_mangle]
pub extern "system" fn Java_com_sounddrop_app_nativebridge_NativeEngine_nativeCreate(
    _env: JNIEnv,
    _class: JClass,
) -> jlong {
    let handle = Box::new(NativeClientHandle::new());
    Box::into_raw(handle) as jlong
}

#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "system" fn Java_com_sounddrop_app_nativebridge_NativeEngine_nativeConnect(
    mut env: JNIEnv,
    _class: JClass,
    handle: jlong,
    host: JString,
    control_port: jint,
    pin: JString,
    transport_mode: jint,
    codec_mode: jint,
    frame_ms: jint,
    enable_mic: jint,
) -> jint {
    if handle == 0 {
        return -1;
    }
    let client = unsafe { &*(handle as *const NativeClientHandle) };
    let host_str: String = env.get_string(&host).map(|s| s.into()).unwrap_or_default();
    let pin_str: String = env.get_string(&pin).map(|s| s.into()).unwrap_or_default();
    client.connect(
        host_str,
        control_port as u16,
        pin_str,
        transport_mode,
        codec_mode,
        frame_ms.max(5) as u16,
        enable_mic != 0,
    )
}

#[no_mangle]
pub extern "system" fn Java_com_sounddrop_app_nativebridge_NativeEngine_nativeReadPlaybackPcm(
    env: JNIEnv,
    _class: JClass,
    handle: jlong,
    out_buffer: JByteBuffer,
    max_bytes: jint,
) -> jint {
    if handle == 0 || max_bytes <= 0 {
        return 0;
    }
    let client = unsafe { &*(handle as *const NativeClientHandle) };
    let Ok(ptr) = env.get_direct_buffer_address(&out_buffer) else {
        return 0;
    };
    let slice = unsafe { std::slice::from_raw_parts_mut(ptr, max_bytes as usize) };
    client.read_playback_pcm(slice) as jint
}

#[no_mangle]
pub extern "system" fn Java_com_sounddrop_app_nativebridge_NativeEngine_nativeWriteMicPcm(
    env: JNIEnv,
    _class: JClass,
    handle: jlong,
    in_buffer: JByteBuffer,
    num_bytes: jint,
) -> jint {
    if handle == 0 || num_bytes <= 0 {
        return 0;
    }
    let client = unsafe { &*(handle as *const NativeClientHandle) };
    let Ok(ptr) = env.get_direct_buffer_address(&in_buffer) else {
        return 0;
    };
    let slice = unsafe { std::slice::from_raw_parts(ptr, num_bytes as usize) };
    client.write_mic_pcm(slice) as jint
}

#[no_mangle]
pub extern "system" fn Java_com_sounddrop_app_nativebridge_NativeEngine_nativeSetVolume(
    _env: JNIEnv,
    _class: JClass,
    handle: jlong,
    volume: jfloat,
) {
    if handle == 0 {
        return;
    }
    let client = unsafe { &*(handle as *const NativeClientHandle) };
    client
        .state
        .volume_bits
        .store(volume.clamp(0.0, 1.5).to_bits(), Ordering::Relaxed);
}

#[no_mangle]
pub extern "system" fn Java_com_sounddrop_app_nativebridge_NativeEngine_nativeGetTelemetryJson(
    env: JNIEnv,
    _class: JClass,
    handle: jlong,
) -> jstring {
    let json = if handle == 0 {
        "{}".to_string()
    } else {
        let client = unsafe { &*(handle as *const NativeClientHandle) };
        serde_json::to_string(&client.state.telemetry()).unwrap_or_else(|_| "{}".into())
    };
    env.new_string(json)
        .map(|s| s.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
pub extern "system" fn Java_com_sounddrop_app_nativebridge_NativeEngine_nativeDisconnect(
    _env: JNIEnv,
    _class: JClass,
    handle: jlong,
) {
    if handle == 0 {
        return;
    }
    let client = unsafe { &*(handle as *const NativeClientHandle) };
    client.disconnect();
}

#[no_mangle]
pub extern "system" fn Java_com_sounddrop_app_nativebridge_NativeEngine_nativeDestroy(
    _env: JNIEnv,
    _class: JClass,
    handle: jlong,
) {
    if handle == 0 {
        return;
    }
    unsafe {
        let boxed = Box::from_raw(handle as *mut NativeClientHandle);
        boxed.disconnect();
    }
}

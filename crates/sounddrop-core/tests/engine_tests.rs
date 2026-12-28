use sounddrop_core::{EngineConfig, SoundDropEngine};
use sounddrop_protocol::{
    compute_pin_proof, derive_session_keys, read_control_frame, write_control_frame, Codec,
    ControlMessage, EphemeralKeypair, HelloPayload, PairResponsePayload, SessionCipher,
    SessionConfig, StreamDirection, TransportMode, PROTOCOL_VERSION,
};
use tokio::net::TcpStream;

#[tokio::test]
async fn control_handshake_and_session_negotiation() {
    let cfg = EngineConfig {
        control_port: 0,
        media_udp_port: 0,
        usb_media_tcp_port: 0,
        enable_mdns: false,
        ..Default::default()
    };
    let engine = SoundDropEngine::new(cfg);
    engine.start().await.expect("start engine");
    let pairing = engine.pairing_info();

    let mut stream = TcpStream::connect(("127.0.0.1", pairing.control_port))
        .await
        .expect("connect control");

    let client_kp = EphemeralKeypair::generate();
    let client_pub = client_kp.public_bytes();
    write_control_frame(
        &mut stream,
        &ControlMessage::Hello(HelloPayload {
            protocol_version: PROTOCOL_VERSION,
            app_version: "0.1.0-test".into(),
            device_name: "Test Phone".into(),
            os: "android".into(),
            public_key_hex: client_kp.public_hex(),
            fingerprint: "deadbeef".into(),
            supports_opus: true,
        }),
    )
    .await
    .expect("send hello");

    let server_hello = match read_control_frame(&mut stream).await.expect("read hello") {
        ControlMessage::Hello(h) => h,
        other => panic!("unexpected message: {other:?}"),
    };
    let server_pub =
        sounddrop_protocol::crypto::decode_public_key_hex(&server_hello.public_key_hex).unwrap();
    let secret = client_kp.diffie_hellman(&server_pub);
    let proof = compute_pin_proof(&secret, &pairing.pin, &client_pub, &server_pub).unwrap();

    write_control_frame(
        &mut stream,
        &ControlMessage::PairResponse(PairResponsePayload {
            pin_proof_hex: proof,
        }),
    )
    .await
    .expect("send pin proof");

    match read_control_frame(&mut stream).await.expect("challenge") {
        ControlMessage::PairChallenge(c) => assert!(c.accepted, "PIN should be accepted"),
        other => panic!("unexpected challenge: {other:?}"),
    }

    write_control_frame(
        &mut stream,
        &ControlMessage::SessionConfig(SessionConfig {
            sample_rate: 48_000,
            channels: 2,
            codec: Codec::Pcm16,
            frame_ms: 10,
            bitrate_kbps: 192,
            transport: TransportMode::Udp,
            direction: StreamDirection::PcToPhone,
            client_udp_port: Some(59999),
        }),
    )
    .await
    .expect("send session config");

    match read_control_frame(&mut stream).await.expect("ready") {
        ControlMessage::SessionReady(r) => {
            assert!(r.session_id > 0);
            assert_eq!(r.config.codec, Codec::Pcm16);
            let keys = derive_session_keys(&secret, &client_pub, &server_pub).unwrap();
            let _cipher = SessionCipher::new(&keys);
        }
        other => panic!("unexpected ready: {other:?}"),
    }

    engine.stop();
}

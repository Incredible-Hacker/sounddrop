use sounddrop_protocol::{
    compute_identity_fingerprint, compute_pin_proof, decode_media_packet, derive_session_keys,
    encode_media_packet, generate_pin, verify_pin_proof, Codec, EphemeralKeypair, PacketFlags,
    PacketHeader, PairingUri, SessionCipher, HEADER_LEN, PROTOCOL_VERSION,
};

#[test]
fn packet_header_roundtrip() {
    let hdr = PacketHeader {
        version: PROTOCOL_VERSION,
        flags: PacketFlags::ENCRYPTED.with(PacketFlags::FEC),
        codec: Codec::Opus,
        session_id: 0xDEAD_BEEF,
        seq: 42_001,
        timestamp_us: 1_798_000_000_123,
    };
    let mut buf = [0u8; HEADER_LEN];
    hdr.encode(&mut buf);
    let parsed = PacketHeader::decode(&buf).expect("decode header");
    assert_eq!(parsed, hdr);
}

#[test]
fn aead_media_packet_roundtrip_and_tamper_rejection() {
    let client = EphemeralKeypair::generate();
    let server = EphemeralKeypair::generate();
    let c_pub = client.public_bytes();
    let s_pub = server.public_bytes();
    let secret = client.diffie_hellman(&s_pub);
    let keys = derive_session_keys(&secret, &c_pub, &s_pub).expect("derive keys");
    let cipher = SessionCipher::new(&keys);

    let header = PacketHeader {
        version: PROTOCOL_VERSION,
        flags: PacketFlags::NONE,
        codec: Codec::Opus,
        session_id: 12345,
        seq: 7,
        timestamp_us: 999_999,
    };
    let payload = b"low-latency audio frame bytes";
    let mut wire = encode_media_packet(header, payload, Some(&cipher)).expect("encode");

    let (dec_hdr, dec_payload) = decode_media_packet(&wire, Some(&cipher)).expect("decode");
    assert!(dec_hdr.flags.contains(PacketFlags::ENCRYPTED));
    assert_eq!(dec_hdr.seq, 7);
    assert_eq!(dec_payload, payload);

    // Flip a byte in the header (AAD check must reject)
    wire[10] ^= 0x01;
    assert!(decode_media_packet(&wire, Some(&cipher)).is_err());

    // Restore header and flip a byte in the ciphertext (tag check must reject)
    wire[10] ^= 0x01;
    let last = wire.len() - 1;
    wire[last] ^= 0x80;
    assert!(decode_media_packet(&wire, Some(&cipher)).is_err());
}

#[test]
fn pin_pairing_confirmation() {
    let client = EphemeralKeypair::generate();
    let server = EphemeralKeypair::generate();
    let c_pub = client.public_bytes();
    let s_pub = server.public_bytes();

    let c_secret = client.diffie_hellman(&s_pub);
    let s_secret = server.diffie_hellman(&c_pub);
    assert_eq!(c_secret, s_secret);

    let pin = generate_pin();
    assert_eq!(pin.len(), 6);

    let proof = compute_pin_proof(&c_secret, &pin, &c_pub, &s_pub).expect("proof");
    assert!(verify_pin_proof(&s_secret, &pin, &c_pub, &s_pub, &proof));
    assert!(!verify_pin_proof(
        &s_secret, "000000", &c_pub, &s_pub, &proof
    ));
}

#[test]
fn pairing_uri_roundtrip() {
    let kp = EphemeralKeypair::generate();
    let fp = compute_identity_fingerprint(&kp.public_bytes());
    let uri = PairingUri {
        version: 1,
        name: "cachyos-desktop".into(),
        ip: "192.168.1.10".into(),
        port: 59420,
        fingerprint: fp,
        pin: "482910".into(),
    };
    let raw = uri.to_uri_string();
    assert!(raw.starts_with("sounddrop://pair?"));
    let parsed = PairingUri::parse(&raw).expect("parse uri");
    assert_eq!(parsed, uri);
}

use sounddrop_audio::{
    opus_available, AdaptiveJitterBuffer, AudioDecoder, AudioEncoder, JitterConfig, LevelMeter,
    PopResult,
};
use sounddrop_protocol::Codec;

#[test]
fn jitter_buffer_reorders_and_signals_plc() {
    let mut jb = AdaptiveJitterBuffer::new(JitterConfig {
        frame_ms: 10,
        min_depth_ms: 20,
        max_depth_ms: 60,
    });

    // Push out-of-order: 0, 2 (seq 1 missing), then 3
    jb.push(0, 0, vec![0]);
    assert_eq!(jb.pop(), PopResult::Buffering);
    jb.push(2, 20_000, vec![2]);
    // 2 frames buffered -> buffering ends
    assert_eq!(jb.pop(), PopResult::Frame(vec![0]));
    // seq 1 missing while seq 2 exists -> MissingPlc
    assert_eq!(jb.pop(), PopResult::MissingPlc);
    // seq 2 available
    assert_eq!(jb.pop(), PopResult::Frame(vec![2]));
    // Empty -> Buffering + underrun
    assert_eq!(jb.pop(), PopResult::Buffering);
    assert_eq!(jb.stats().underruns, 1);
    assert_eq!(jb.stats().lost_packets, 1);
}

#[test]
fn pcm16_codec_roundtrip() {
    let mut enc = AudioEncoder::new(Codec::Pcm16, 48_000, 2, 10, 192).expect("enc");
    let mut dec = AudioDecoder::new(Codec::Pcm16, 48_000, 2, 10).expect("dec");
    let input: Vec<i16> = (0..960).map(|i| ((i * 37) % 10_000) as i16).collect();
    let encoded = enc.encode(&input).expect("encode");
    assert_eq!(encoded.len(), 960 * 2);
    let decoded = dec.decode(Some(&encoded)).expect("decode");
    assert_eq!(decoded, input);

    // PLC generates full frame without panic
    let plc = dec.decode(None).expect("plc");
    assert_eq!(plc.len(), 960);
}

#[test]
fn opus_codec_roundtrip_when_available() {
    if !opus_available() {
        return;
    }
    let mut enc = AudioEncoder::new(Codec::Opus, 48_000, 2, 10, 192).expect("opus enc");
    let mut dec = AudioDecoder::new(Codec::Opus, 48_000, 2, 10).expect("opus dec");

    // 440Hz sine wave stereo 10ms (480 samples/channel)
    let mut pcm = Vec::with_capacity(960);
    for i in 0..480 {
        let s =
            ((2.0 * std::f32::consts::PI * 440.0 * i as f32 / 48_000.0).sin() * 12_000.0) as i16;
        pcm.push(s);
        pcm.push(s);
    }

    let pkt = enc.encode(&pcm).expect("opus encode");
    assert!(!pkt.is_empty() && pkt.len() < pcm.len() * 2);

    let out = dec.decode(Some(&pkt)).expect("opus decode");
    assert_eq!(out.len(), 960);

    let plc = dec.decode(None).expect("opus plc");
    assert_eq!(plc.len(), 960);
}

#[test]
fn vu_meter_levels() {
    let mut meter = LevelMeter::new();
    let silence = vec![0i16; 960];
    let s_lvl = meter.compute_stereo_i16(&silence);
    assert!(s_lvl.left_rms_db <= -59.9);
    assert!(!s_lvl.clipping);

    let loud = vec![32700i16; 960];
    let l_lvl = meter.compute_stereo_i16(&loud);
    assert!(l_lvl.left_rms_db > -1.0);
    assert!(l_lvl.clipping);
    assert_eq!(l_lvl.spectrum.len(), 32);
    assert_eq!(l_lvl.waveform.len(), 64);
}

#[test]
fn jitter_buffer_handles_out_of_order_timestamps_without_overflow() {
    let mut jb = AdaptiveJitterBuffer::new(JitterConfig::low(10));
    jb.push(10, 100_000, vec![1]);
    // Out-of-order earlier timestamp must not cause huge unsigned wrap in jitter estimate
    jb.push(9, 90_000, vec![0]);
    jb.push(11, 110_000, vec![2]);
    let stats = jb.stats();
    assert!(
        stats.jitter_ms.is_finite() && stats.jitter_ms < 500.0,
        "unexpected jitter overflow: {}",
        stats.jitter_ms
    );
}

use std::time::Instant;

use serde::{Deserialize, Serialize};

const RING_CAPACITY: usize = 64;

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct JitterConfig {
    pub frame_ms: u16,
    pub min_depth_ms: u16,
    pub max_depth_ms: u16,
}

impl JitterConfig {
    pub fn ultra_low(frame_ms: u16) -> Self {
        Self {
            frame_ms,
            min_depth_ms: 10,
            max_depth_ms: 40,
        }
    }

    pub fn low(frame_ms: u16) -> Self {
        Self {
            frame_ms,
            min_depth_ms: 20,
            max_depth_ms: 60,
        }
    }

    pub fn balanced(frame_ms: u16) -> Self {
        Self {
            frame_ms,
            min_depth_ms: 35,
            max_depth_ms: 100,
        }
    }

    pub fn stable(frame_ms: u16) -> Self {
        Self {
            frame_ms,
            min_depth_ms: 60,
            max_depth_ms: 160,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default)]
pub struct JitterStats {
    pub buffer_ms: f32,
    pub target_ms: f32,
    pub jitter_ms: f32,
    pub packet_loss_pct: f32,
    pub received_packets: u64,
    pub lost_packets: u64,
    pub late_drops: u64,
    pub underruns: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PopResult {
    Frame(Vec<u8>),
    MissingPlc,
    Buffering,
}

struct Slot {
    seq: u32,
    data: Vec<u8>,
}

pub struct AdaptiveJitterBuffer {
    config: JitterConfig,
    slots: Vec<Option<Slot>>,
    initialized: bool,
    buffering: bool,
    next_play_seq: u32,
    highest_seq: u32,
    target_frames: usize,
    jitter_ms: f64,
    last_arrival: Option<(Instant, u64)>,
    received: u64,
    lost: u64,
    late_drops: u64,
    underruns: u64,
    buffered_count: usize,
}

impl AdaptiveJitterBuffer {
    pub fn new(config: JitterConfig) -> Self {
        let mut slots = Vec::with_capacity(RING_CAPACITY);
        slots.resize_with(RING_CAPACITY, || None);
        let min_frames = Self::ms_to_frames(config.min_depth_ms, config.frame_ms);
        Self {
            config,
            slots,
            initialized: false,
            buffering: true,
            next_play_seq: 0,
            highest_seq: 0,
            target_frames: min_frames,
            jitter_ms: 0.0,
            last_arrival: None,
            received: 0,
            lost: 0,
            late_drops: 0,
            underruns: 0,
            buffered_count: 0,
        }
    }

    fn ms_to_frames(ms: u16, frame_ms: u16) -> usize {
        let f = frame_ms.max(1) as usize;
        (ms as usize).div_ceil(f).clamp(1, RING_CAPACITY / 2)
    }

    fn seq_diff(a: u32, b: u32) -> i32 {
        a.wrapping_sub(b) as i32
    }

    pub fn push(&mut self, seq: u32, timestamp_us: u64, data: Vec<u8>) {
        let now = Instant::now();
        if let Some((prev_time, prev_ts_us)) = self.last_arrival {
            let arrival_diff_ms = now.duration_since(prev_time).as_secs_f64() * 1000.0;
            let ts_diff_ms = (timestamp_us.wrapping_sub(prev_ts_us) as i64 as f64) / 1000.0;
            let d = (arrival_diff_ms - ts_diff_ms).abs().min(500.0);
            // RFC 3550 EWMA jitter estimator
            self.jitter_ms += (d - self.jitter_ms) / 16.0;
            self.update_target_depth();
        }
        self.last_arrival = Some((now, timestamp_us));
        self.received += 1;

        if !self.initialized {
            self.initialized = true;
            self.next_play_seq = seq;
            self.highest_seq = seq;
        } else {
            let diff_from_play = Self::seq_diff(seq, self.next_play_seq);
            if diff_from_play < 0 {
                // Packet arrived too late for playout.
                self.late_drops += 1;
                return;
            }
            if diff_from_play >= RING_CAPACITY as i32 {
                // Huge jump (e.g. pause or sender restart) — reset buffer to new seq.
                self.clear_slots();
                self.next_play_seq = seq;
                self.highest_seq = seq;
                self.buffering = true;
            } else if Self::seq_diff(seq, self.highest_seq) > 0 {
                self.highest_seq = seq;
            }
        }

        let idx = (seq as usize) % RING_CAPACITY;
        if self.slots[idx].is_none() {
            self.buffered_count += 1;
        }
        self.slots[idx] = Some(Slot { seq, data });

        if self.buffering && self.buffered_count >= self.target_frames {
            self.buffering = false;
        }
    }

    pub fn pop(&mut self) -> PopResult {
        if !self.initialized || self.buffering {
            return PopResult::Buffering;
        }

        let idx = (self.next_play_seq as usize) % RING_CAPACITY;
        if let Some(slot) = self.slots[idx].as_ref() {
            if slot.seq == self.next_play_seq {
                let taken = self.slots[idx].take().unwrap();
                self.buffered_count = self.buffered_count.saturating_sub(1);
                self.next_play_seq = self.next_play_seq.wrapping_add(1);
                return PopResult::Frame(taken.data);
            }
        }

        // Check if future packets exist (single/burst loss -> trigger PLC).
        if self.buffered_count > 0 {
            self.lost += 1;
            self.next_play_seq = self.next_play_seq.wrapping_add(1);
            return PopResult::MissingPlc;
        }

        // Buffer drained completely -> underrun and re-buffer.
        self.underruns += 1;
        self.buffering = true;
        PopResult::Buffering
    }

    fn update_target_depth(&mut self) {
        let desired_ms = (self.jitter_ms * 2.5 + self.config.frame_ms as f64).clamp(
            self.config.min_depth_ms as f64,
            self.config.max_depth_ms as f64,
        );
        self.target_frames = Self::ms_to_frames(desired_ms.ceil() as u16, self.config.frame_ms);
    }

    fn clear_slots(&mut self) {
        for slot in &mut self.slots {
            *slot = None;
        }
        self.buffered_count = 0;
    }

    pub fn reset(&mut self) {
        self.clear_slots();
        self.initialized = false;
        self.buffering = true;
        self.last_arrival = None;
    }

    pub fn stats(&self) -> JitterStats {
        let total = self.received + self.lost;
        let loss_pct = if total > 0 {
            (self.lost as f32 / total as f32) * 100.0
        } else {
            0.0
        };
        JitterStats {
            buffer_ms: (self.buffered_count as u16 * self.config.frame_ms) as f32,
            target_ms: (self.target_frames as u16 * self.config.frame_ms) as f32,
            jitter_ms: self.jitter_ms as f32,
            packet_loss_pct: loss_pct,
            received_packets: self.received,
            lost_packets: self.lost,
            late_drops: self.late_drops,
            underruns: self.underruns,
        }
    }
}

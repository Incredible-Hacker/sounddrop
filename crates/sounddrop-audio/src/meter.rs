use serde::{Deserialize, Serialize};
use std::f32::consts::PI;

pub const SPECTRUM_BANDS: usize = 32;
pub const WAVEFORM_SAMPLES: usize = 64;
const FFT_SIZE: usize = 256;
const MIN_DB: f32 = -60.0;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AudioLevels {
    pub left_rms_db: f32,
    pub right_rms_db: f32,
    pub left_peak_db: f32,
    pub right_peak_db: f32,
    pub clipping: bool,
    #[serde(default)]
    pub spectrum: Vec<f32>,
    #[serde(default)]
    pub waveform: Vec<f32>,
}

#[derive(Debug)]
pub struct LevelMeter {
    left_peak: f32,
    right_peak: f32,
    smoothed_bands: [f32; SPECTRUM_BANDS],
    window: [f32; FFT_SIZE],
    mono_ring: [f32; FFT_SIZE],
    ring_pos: usize,
}

impl Default for LevelMeter {
    fn default() -> Self {
        Self::new()
    }
}

impl LevelMeter {
    pub fn new() -> Self {
        let mut window = [0.0f32; FFT_SIZE];
        for (i, w) in window.iter_mut().enumerate() {
            *w = 0.5 * (1.0 - (2.0 * PI * i as f32 / (FFT_SIZE as f32 - 1.0)).cos());
        }
        Self {
            left_peak: 0.0,
            right_peak: 0.0,
            smoothed_bands: [0.0; SPECTRUM_BANDS],
            window,
            mono_ring: [0.0; FFT_SIZE],
            ring_pos: 0,
        }
    }

    pub fn compute_stereo_i16(&mut self, samples: &[i16]) -> AudioLevels {
        if samples.len() < 2 {
            return AudioLevels {
                left_rms_db: MIN_DB,
                right_rms_db: MIN_DB,
                left_peak_db: MIN_DB,
                right_peak_db: MIN_DB,
                clipping: false,
                spectrum: self.smoothed_bands.to_vec(),
                waveform: vec![0.0; WAVEFORM_SAMPLES],
            };
        }

        let mut sum_sq_l = 0.0f64;
        let mut sum_sq_r = 0.0f64;
        let mut max_l = 0.0f32;
        let mut max_r = 0.0f32;
        let mut frames = 0usize;

        for pair in samples.as_chunks::<2>().0 {
            let ls = pair[0] as f32 / 32768.0;
            let rs = pair[1] as f32 / 32768.0;
            let l = ls.abs();
            let r = rs.abs();
            sum_sq_l += (l as f64) * (l as f64);
            sum_sq_r += (r as f64) * (r as f64);
            if l > max_l {
                max_l = l;
            }
            if r > max_r {
                max_r = r;
            }
            self.mono_ring[self.ring_pos] = 0.5 * (ls + rs);
            self.ring_pos = (self.ring_pos + 1) % FFT_SIZE;
            frames += 1;
        }

        let rms_l = (sum_sq_l / frames as f64).sqrt() as f32;
        let rms_r = (sum_sq_r / frames as f64).sqrt() as f32;

        // Smooth peak hold decay
        self.left_peak = max_l.max(self.left_peak * 0.90);
        self.right_peak = max_r.max(self.right_peak * 0.90);

        // Extract ordered mono buffer for FFT and waveform
        let mut re = [0.0f32; FFT_SIZE];
        let mut im = [0.0f32; FFT_SIZE];
        let mut waveform = Vec::with_capacity(WAVEFORM_SAMPLES);
        let wave_step = FFT_SIZE / WAVEFORM_SAMPLES;

        for (i, dst) in re.iter_mut().enumerate() {
            let s = self.mono_ring[(self.ring_pos + i) % FFT_SIZE];
            *dst = s * self.window[i];
            if i % wave_step == 0 {
                waveform.push(s.clamp(-1.0, 1.0));
            }
        }

        fft_in_place(&mut re, &mut im);

        // Compute magnitude of positive frequencies (bins 1..FFT_SIZE/2) into 32 log-spaced bands
        let half = FFT_SIZE / 2;
        let min_bin = 1.0f32;
        let max_bin = (half - 1) as f32;
        let norm = 2.0 / (FFT_SIZE as f32 * 0.5); // compensate Hann coherent gain

        for (b, smoothed) in self.smoothed_bands.iter_mut().enumerate() {
            let t0 = b as f32 / SPECTRUM_BANDS as f32;
            let t1 = (b + 1) as f32 / SPECTRUM_BANDS as f32;
            let start = (min_bin * (max_bin / min_bin).powf(t0)).floor() as usize;
            let end = (min_bin * (max_bin / min_bin).powf(t1)).ceil() as usize;
            let start = start.clamp(1, half - 1);
            let end = end.max(start + 1).min(half);

            let mut peak_mag = 0.0f32;
            for k in start..end {
                let mag = (re[k] * re[k] + im[k] * im[k]).sqrt() * norm;
                if mag > peak_mag {
                    peak_mag = mag;
                }
            }
            let db = linear_to_db(peak_mag);
            let level = ((db - MIN_DB) / -MIN_DB).clamp(0.0, 1.0);
            // Fast attack, smooth studio release
            let prev = *smoothed;
            *smoothed = if level > prev {
                prev + (level - prev) * 0.65
            } else {
                prev * 0.80 + level * 0.20
            };
        }

        AudioLevels {
            left_rms_db: linear_to_db(rms_l),
            right_rms_db: linear_to_db(rms_r),
            left_peak_db: linear_to_db(self.left_peak),
            right_peak_db: linear_to_db(self.right_peak),
            clipping: max_l >= 0.99 || max_r >= 0.99,
            spectrum: self.smoothed_bands.to_vec(),
            waveform,
        }
    }
}

fn fft_in_place(re: &mut [f32; FFT_SIZE], im: &mut [f32; FFT_SIZE]) {
    // Bit-reversal permutation
    let mut j = 0usize;
    for i in 1..FFT_SIZE {
        let mut bit = FFT_SIZE >> 1;
        while (j & bit) != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }

    // Iterative Cooley-Tukey radix-2 butterfly
    let mut len = 2usize;
    while len <= FFT_SIZE {
        let half = len / 2;
        let angle = -2.0 * PI / len as f32;
        let wlen_re = angle.cos();
        let wlen_im = angle.sin();
        let mut i = 0;
        while i < FFT_SIZE {
            let mut w_re = 1.0f32;
            let mut w_im = 0.0f32;
            for k in 0..half {
                let u_re = re[i + k];
                let u_im = im[i + k];
                let v_re = re[i + k + half] * w_re - im[i + k + half] * w_im;
                let v_im = re[i + k + half] * w_im + im[i + k + half] * w_re;
                re[i + k] = u_re + v_re;
                im[i + k] = u_im + v_im;
                re[i + k + half] = u_re - v_re;
                im[i + k + half] = u_im - v_im;
                let next_re = w_re * wlen_re - w_im * wlen_im;
                w_im = w_re * wlen_im + w_im * wlen_re;
                w_re = next_re;
            }
            i += len;
        }
        len <<= 1;
    }
}

pub fn linear_to_db(amp: f32) -> f32 {
    if amp <= 1e-4 {
        MIN_DB
    } else {
        (20.0 * amp.log10()).clamp(MIN_DB, 0.0)
    }
}

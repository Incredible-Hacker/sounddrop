use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default)]
pub struct AudioLevels {
    pub left_rms_db: f32,
    pub right_rms_db: f32,
    pub left_peak_db: f32,
    pub right_peak_db: f32,
    pub clipping: bool,
}

const MIN_DB: f32 = -60.0;

#[derive(Debug, Default)]
pub struct LevelMeter {
    left_peak: f32,
    right_peak: f32,
}

impl LevelMeter {
    pub fn new() -> Self {
        Self {
            left_peak: 0.0,
            right_peak: 0.0,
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
            };
        }

        let mut sum_sq_l = 0.0f64;
        let mut sum_sq_r = 0.0f64;
        let mut max_l = 0.0f32;
        let mut max_r = 0.0f32;
        let mut frames = 0usize;

        for pair in samples.as_chunks::<2>().0 {
            let l = (pair[0] as f32 / 32768.0).abs();
            let r = (pair[1] as f32 / 32768.0).abs();
            sum_sq_l += (l as f64) * (l as f64);
            sum_sq_r += (r as f64) * (r as f64);
            if l > max_l {
                max_l = l;
            }
            if r > max_r {
                max_r = r;
            }
            frames += 1;
        }

        let rms_l = (sum_sq_l / frames as f64).sqrt() as f32;
        let rms_r = (sum_sq_r / frames as f64).sqrt() as f32;

        // Smooth peak hold decay
        self.left_peak = max_l.max(self.left_peak * 0.90);
        self.right_peak = max_r.max(self.right_peak * 0.90);

        AudioLevels {
            left_rms_db: linear_to_db(rms_l),
            right_rms_db: linear_to_db(rms_r),
            left_peak_db: linear_to_db(self.left_peak),
            right_peak_db: linear_to_db(self.right_peak),
            clipping: max_l >= 0.99 || max_r >= 0.99,
        }
    }
}

pub fn linear_to_db(amp: f32) -> f32 {
    if amp <= 1e-4 {
        MIN_DB
    } else {
        (20.0 * amp.log10()).clamp(MIN_DB, 0.0)
    }
}

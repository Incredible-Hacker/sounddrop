use sounddrop_protocol::Codec;

use crate::AudioError;

pub fn opus_available() -> bool {
    cfg!(has_opus)
}

pub enum AudioEncoder {
    #[cfg(has_opus)]
    Opus(crate::opus_ffi::OpusEncoder),
    Pcm16 {
        frame_samples: usize,
        channels: usize,
    },
}

impl AudioEncoder {
    pub fn new(
        codec: Codec,
        sample_rate: u32,
        channels: u16,
        frame_ms: u16,
        bitrate_kbps: u32,
    ) -> Result<Self, AudioError> {
        match codec {
            Codec::Opus => {
                #[cfg(has_opus)]
                {
                    let enc = crate::opus_ffi::OpusEncoder::new(
                        sample_rate,
                        channels,
                        frame_ms,
                        bitrate_kbps,
                    )?;
                    Ok(Self::Opus(enc))
                }
                #[cfg(not(has_opus))]
                {
                    let _ = (sample_rate, channels, frame_ms, bitrate_kbps);
                    Err(AudioError::CodecUnavailable("opus".into()))
                }
            }
            Codec::Pcm16 => Ok(Self::Pcm16 {
                frame_samples: ((sample_rate as u64 * frame_ms as u64) / 1000) as usize,
                channels: channels as usize,
            }),
        }
    }

    pub fn codec(&self) -> Codec {
        match self {
            #[cfg(has_opus)]
            Self::Opus(_) => Codec::Opus,
            Self::Pcm16 { .. } => Codec::Pcm16,
        }
    }

    pub fn set_bitrate_kbps(&mut self, bitrate_kbps: u32) {
        match self {
            #[cfg(has_opus)]
            Self::Opus(enc) => enc.set_bitrate_kbps(bitrate_kbps),
            Self::Pcm16 { .. } => {
                let _ = bitrate_kbps;
            }
        }
    }

    pub fn encode(&mut self, pcm_i16: &[i16]) -> Result<Vec<u8>, AudioError> {
        match self {
            #[cfg(has_opus)]
            Self::Opus(enc) => enc.encode(pcm_i16),
            Self::Pcm16 {
                frame_samples,
                channels,
            } => {
                let expected = *frame_samples * *channels;
                let slice = if pcm_i16.len() >= expected {
                    &pcm_i16[..expected]
                } else {
                    pcm_i16
                };
                let mut out = Vec::with_capacity(slice.len() * 2);
                for &sample in slice {
                    out.extend_from_slice(&sample.to_le_bytes());
                }
                Ok(out)
            }
        }
    }
}

pub enum AudioDecoder {
    #[cfg(has_opus)]
    Opus(crate::opus_ffi::OpusDecoder),
    Pcm16 {
        frame_samples: usize,
        channels: usize,
        last_sample: Vec<i16>,
    },
}

impl AudioDecoder {
    pub fn new(
        codec: Codec,
        sample_rate: u32,
        channels: u16,
        frame_ms: u16,
    ) -> Result<Self, AudioError> {
        match codec {
            Codec::Opus => {
                #[cfg(has_opus)]
                {
                    let dec = crate::opus_ffi::OpusDecoder::new(sample_rate, channels, frame_ms)?;
                    Ok(Self::Opus(dec))
                }
                #[cfg(not(has_opus))]
                {
                    let _ = (sample_rate, channels, frame_ms);
                    Err(AudioError::CodecUnavailable("opus".into()))
                }
            }
            Codec::Pcm16 => Ok(Self::Pcm16 {
                frame_samples: ((sample_rate as u64 * frame_ms as u64) / 1000) as usize,
                channels: channels as usize,
                last_sample: vec![0i16; channels as usize],
            }),
        }
    }

    pub fn decode(&mut self, data: Option<&[u8]>) -> Result<Vec<i16>, AudioError> {
        match self {
            #[cfg(has_opus)]
            Self::Opus(dec) => dec.decode(data),
            Self::Pcm16 {
                frame_samples,
                channels,
                last_sample,
            } => {
                let total = *frame_samples * *channels;
                match data {
                    Some(bytes) => {
                        let mut out = Vec::with_capacity(bytes.len() / 2);
                        for chunk in bytes.as_chunks::<2>().0 {
                            out.push(i16::from_le_bytes(*chunk));
                        }
                        if out.len() >= *channels {
                            last_sample.copy_from_slice(&out[out.len() - *channels..]);
                        }
                        Ok(out)
                    }
                    None => {
                        // Gentle fade-out PLC to avoid harsh clicks on dropped PCM frames.
                        let mut out = vec![0i16; total];
                        for frame in 0..*frame_samples {
                            let gain = 1.0 - (frame as f32 / (*frame_samples as f32).max(1.0));
                            for ch in 0..*channels {
                                out[frame * *channels + ch] =
                                    (last_sample[ch] as f32 * gain) as i16;
                            }
                        }
                        last_sample.fill(0);
                        Ok(out)
                    }
                }
            }
        }
    }
}

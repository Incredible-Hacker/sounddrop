#![allow(non_camel_case_types)]

use std::ffi::c_int;
use std::ptr::NonNull;

use crate::AudioError;

pub const OPUS_OK: c_int = 0;
pub const OPUS_APPLICATION_RESTRICTED_LOWDELAY: c_int = 2051;
pub const OPUS_SET_BITRATE_REQUEST: c_int = 4002;
pub const OPUS_SET_INBAND_FEC_REQUEST: c_int = 4012;
pub const OPUS_SET_PACKET_LOSS_PERC_REQUEST: c_int = 4014;
pub const OPUS_SET_COMPLEXITY_REQUEST: c_int = 4010;
pub const OPUS_SET_SIGNAL_REQUEST: c_int = 4024;
pub const OPUS_SIGNAL_MUSIC: c_int = 3002;

#[repr(C)]
pub struct OpusEncoderRaw {
    _private: [u8; 0],
}

#[repr(C)]
pub struct OpusDecoderRaw {
    _private: [u8; 0],
}

#[link(name = "opus")]
extern "C" {
    fn opus_encoder_create(
        fs: i32,
        channels: c_int,
        application: c_int,
        error: *mut c_int,
    ) -> *mut OpusEncoderRaw;
    fn opus_encoder_destroy(st: *mut OpusEncoderRaw);
    fn opus_encode(
        st: *mut OpusEncoderRaw,
        pcm: *const i16,
        frame_size: c_int,
        data: *mut u8,
        max_data_bytes: i32,
    ) -> i32;
    fn opus_encoder_ctl(st: *mut OpusEncoderRaw, request: c_int, ...) -> c_int;

    fn opus_decoder_create(fs: i32, channels: c_int, error: *mut c_int) -> *mut OpusDecoderRaw;
    fn opus_decoder_destroy(st: *mut OpusDecoderRaw);
    fn opus_decode(
        st: *mut OpusDecoderRaw,
        data: *const u8,
        len: i32,
        pcm: *mut i16,
        frame_size: c_int,
        decode_fec: c_int,
    ) -> c_int;
}

pub struct OpusEncoder {
    ptr: NonNull<OpusEncoderRaw>,
    channels: usize,
    frame_samples: usize,
}

// Opus encoder state is self-contained and safe to move across threads.
unsafe impl Send for OpusEncoder {}

impl OpusEncoder {
    pub fn new(
        sample_rate: u32,
        channels: u16,
        frame_ms: u16,
        bitrate_kbps: u32,
    ) -> Result<Self, AudioError> {
        let mut err: c_int = 0;
        let ptr = unsafe {
            opus_encoder_create(
                sample_rate as i32,
                channels as c_int,
                OPUS_APPLICATION_RESTRICTED_LOWDELAY,
                &mut err,
            )
        };
        if err != OPUS_OK || ptr.is_null() {
            return Err(AudioError::Codec(format!(
                "opus_encoder_create failed with code {err}"
            )));
        }
        let nn = NonNull::new(ptr).expect("checked non-null");
        unsafe {
            let bps = (bitrate_kbps.clamp(32, 510) * 1000) as i32;
            opus_encoder_ctl(nn.as_ptr(), OPUS_SET_BITRATE_REQUEST, bps);
            opus_encoder_ctl(nn.as_ptr(), OPUS_SET_INBAND_FEC_REQUEST, 1 as c_int);
            opus_encoder_ctl(nn.as_ptr(), OPUS_SET_PACKET_LOSS_PERC_REQUEST, 5 as c_int);
            opus_encoder_ctl(nn.as_ptr(), OPUS_SET_COMPLEXITY_REQUEST, 5 as c_int);
            opus_encoder_ctl(nn.as_ptr(), OPUS_SET_SIGNAL_REQUEST, OPUS_SIGNAL_MUSIC);
        }
        let frame_samples = ((sample_rate as u64 * frame_ms as u64) / 1000) as usize;
        Ok(Self {
            ptr: nn,
            channels: channels as usize,
            frame_samples,
        })
    }

    pub fn set_bitrate_kbps(&mut self, bitrate_kbps: u32) {
        let bps = (bitrate_kbps.clamp(32, 510) * 1000) as i32;
        unsafe {
            opus_encoder_ctl(self.ptr.as_ptr(), OPUS_SET_BITRATE_REQUEST, bps);
        }
    }

    pub fn encode(&mut self, pcm_i16: &[i16]) -> Result<Vec<u8>, AudioError> {
        let expected = self.frame_samples * self.channels;
        if pcm_i16.len() < expected {
            return Err(AudioError::InvalidFormat(format!(
                "expected at least {expected} samples, got {}",
                pcm_i16.len()
            )));
        }
        let mut out = vec![0u8; 4000];
        let written = unsafe {
            opus_encode(
                self.ptr.as_ptr(),
                pcm_i16.as_ptr(),
                self.frame_samples as c_int,
                out.as_mut_ptr(),
                out.len() as i32,
            )
        };
        if written < 0 {
            return Err(AudioError::Codec(format!(
                "opus_encode failed with code {written}"
            )));
        }
        out.truncate(written as usize);
        Ok(out)
    }
}

impl Drop for OpusEncoder {
    fn drop(&mut self) {
        unsafe {
            opus_encoder_destroy(self.ptr.as_ptr());
        }
    }
}

pub struct OpusDecoder {
    ptr: NonNull<OpusDecoderRaw>,
    channels: usize,
    frame_samples: usize,
}

unsafe impl Send for OpusDecoder {}

impl OpusDecoder {
    pub fn new(sample_rate: u32, channels: u16, frame_ms: u16) -> Result<Self, AudioError> {
        let mut err: c_int = 0;
        let ptr = unsafe { opus_decoder_create(sample_rate as i32, channels as c_int, &mut err) };
        if err != OPUS_OK || ptr.is_null() {
            return Err(AudioError::Codec(format!(
                "opus_decoder_create failed with code {err}"
            )));
        }
        let frame_samples = ((sample_rate as u64 * frame_ms as u64) / 1000) as usize;
        Ok(Self {
            ptr: NonNull::new(ptr).expect("checked non-null"),
            channels: channels as usize,
            frame_samples,
        })
    }

    pub fn decode(&mut self, data: Option<&[u8]>) -> Result<Vec<i16>, AudioError> {
        let mut pcm = vec![0i16; self.frame_samples * self.channels];
        let decoded = match data {
            Some(bytes) => unsafe {
                opus_decode(
                    self.ptr.as_ptr(),
                    bytes.as_ptr(),
                    bytes.len() as i32,
                    pcm.as_mut_ptr(),
                    self.frame_samples as c_int,
                    0,
                )
            },
            None => unsafe {
                opus_decode(
                    self.ptr.as_ptr(),
                    std::ptr::null(),
                    0,
                    pcm.as_mut_ptr(),
                    self.frame_samples as c_int,
                    0,
                )
            },
        };
        if decoded < 0 {
            return Err(AudioError::Codec(format!(
                "opus_decode failed with code {decoded}"
            )));
        }
        pcm.truncate(decoded as usize * self.channels);
        Ok(pcm)
    }
}

impl Drop for OpusDecoder {
    fn drop(&mut self) {
        unsafe {
            opus_decoder_destroy(self.ptr.as_ptr());
        }
    }
}

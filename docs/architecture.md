# SoundDrop Architecture

## Design Goals

1. **Sub-15ms LAN latency & sub-5ms USB latency** without TCP head-of-line blocking.
2. **Prevent acoustic feedback loops by design** by classifying PipeWire/PulseAudio monitor sources separately from physical microphones.
3. **Shared Rust protocol & crypto core** across Linux/Windows/macOS desktop, CLI daemon, and Android (via JNI FFI).
4. **Zero-trust local networking** with mandatory X25519 + PIN + ChaCha20-Poly1305 encryption.

## Component Flow

### 1. Desktop / CLI (`sounddrop-core` + `apps/desktop` + `sounddrop-cli`)

- **Audio Capture (`sounddrop-audio`):**
  - On Linux, `libpulse-binding` enumerates PulseAudio/PipeWire sinks and sources. Any source ending in `.monitor` is classified as `DeviceKind::OutputMonitor` and recommended as the primary output source. Hardware microphones are tagged `DeviceKind::InputMic` with an explicit feedback warning.
  - Virtual Speaker mode loads `module-null-sink sink_name=sounddrop_speaker` via `pactl` so users can route audio *exclusively* to their phone.
  - Virtual Mic mode loads `module-null-sink sink_name=sounddrop_virtual_mic_sink` + `module-remap-source` (`SoundDrop Virtual Mic`) so Phone → PC audio appears natively in Discord, OBS, Zoom, and browsers.
  - On Windows/macOS, `cpal` provides fallback capture and playback.
- **Encoding & Pacing:**
  - Dedicated real-time-friendly capture thread reads fixed frames (`5ms`, `10ms`, or `20ms` at `48000 Hz` stereo), computes L/R RMS & peak dBFS for VU meters, applies gain/mute, encodes with **Opus (`OPUS_APPLICATION_RESTRICTED_LOWDELAY`, In-Band FEC)** or **PCM16**, encrypts with **ChaCha20-Poly1305**, and transmits immediately.
- **Discovery & USB Bridge:**
  - `mdns-sd` advertises `_sounddrop._tcp.local.` with TXT metadata (`v`, `fp`, `host`, `usb`).
  - `AdbManager` detects connected Android devices and runs `adb -s <serial> reverse tcp:59420 tcp:59420` and `adb -s <serial> reverse tcp:59422 tcp:59422`.

### 2. Android (`crates/sounddrop-android-ffi` + `apps/android`)

- **`libsounddrop_ffi.so` (Rust JNI):** Reuses `sounddrop-protocol` and `sounddrop-audio`'s adaptive jitter buffer directly, guaranteeing 100% wire and cryptographic parity with the desktop server.
- **`libsounddrop_aaudio.so` (C++ NDK):** Opens `AAUDIO_PERFORMANCE_MODE_LOW_LATENCY` streams with `EXCLUSIVE` sharing mode (gracefully falling back to `SHARED`). Reads/writes through lock-free single-producer/single-consumer ring buffers so the audio callback never allocates memory or acquires mutexes.
- **`SoundDropService` (Foreground Service):** Holds `WIFI_MODE_FULL_LOW_LATENCY` and `PARTIAL_WAKE_LOCK` with a persistent notification for uninterrupted background playback and phone-mic capture.

### 3. Website (`apps/web`)

- Built with Next.js 15 App Router, React 19, and Tailwind CSS v4.
- Supports both standard server deployment (Vercel) and static export (`output: 'export'`) for GitHub Pages.

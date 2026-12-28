# Changelog

All notable changes to SoundDrop will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.2.2] - 2026-12-29

### Fixed
- **Android APK crash on Connect (`ArrayIndexOutOfBoundsException`)**: fixed waveform sampling in `AudioFftMeter` (`256 / 48` integer division wrote out-of-bounds index `48` into a 48-element array on the first audio frame) and clamped `numBytes` to `ByteBuffer.capacity()`.
- **Android 14+ foreground microphone crash (`SecurityException`)**: `SoundDropService` now verifies `RECORD_AUDIO` permission before enabling microphone capture or `FOREGROUND_SERVICE_TYPE_MICROPHONE`, falls back to `mediaPlayback` if denied, wraps the stream loop against uncaught exceptions, and uses atomic `StateFlow.update`.
- **Android unit tests**: added `AudioFftMeterTest` covering full PCM frames and oversized byte counts.

## [0.2.1] - 2026-12-29

### Added
- **Real-Time FFT Audio Analyzer (Desktop & Android):**
  - Pure-Rust 256-point Hann-windowed radix-2 FFT (`meter.rs`) computing 32 log-spaced frequency bands and 64-sample waveforms from live PipeWire capture frames, rendered at 60fps in `AudioAnalyzer.tsx` (`Split` / `Spectrum` / `Waveform` + stereo peak meters).
  - Pure-Kotlin 256-point Hann-windowed radix-2 FFT (`AudioAnalyzer.kt`) fed directly from incoming AAudio PCM16 frames in `SoundDropService.kt` (~30fps) with 24-band spectrum, waveform oscilloscope, peak caps, and `Split` / `Spectrum` / `Wave` toggle.

### Changed
- **No Monospace Fonts:** Replaced JetBrains Mono / `FontFamily.Monospace` across Desktop and Android UI with clean sans-serif (`Inter` / Roboto) using `tabular-nums` / `tnum`.

## [0.2.0] - 2026-12-29

### Changed
- **Full UI Refactor (Veritron Design System):**
  - **Desktop:** Rebuilt as a flat two-pane Veritron workstation — compact operational top toolbar, 4-column flat KPI strip (`RTT`, `Jitter`, `Packet Loss`, `Bitrate`), interactive dot-grid **Signal Map** (`Source` → `Encoder` → `Transport` → `Receiver`) with live level meters & jitter histogram, and a full-height right **Session overview** inspector rail with numbered `01`/`02`/`03` audio source queue, USB bridges, engine control chips, and coverage metadata table; bundled offline `Inter` & `JetBrains Mono` fonts with zero-FOUC dark/light theme toggle.
  - **Android:** Refactored Material 3 dark/light palettes and `MainActivity` cards/wells/chips to the exact Veritron graphite/paper + indigo accent tokens with a compact masthead and monospace telemetry wells.
  - **Website:** Aligned CSS tokens, header, footer, typography, and landing/docs styling with Veritron.

## [0.1.2] - 2026-12-29

### Added
- **USB Tethering Support (Core + CLI + Desktop + Android):**
  - Auto-detects USB tethering network interfaces (`rndis_host`, `cdc_ether`, `cdc_ncm`, `enp*u*`, `usb*`, `enx*`), reports direct USB IPs, and checks UFW firewall rules.
  - Desktop displays a dedicated **USB Tethering Active** banner with 1-click IP copy, UFW rule copy, and a **Wi-Fi LAN / USB Tethering** QR switcher in the pairing dialog.
  - Android auto-detects active USB tethering, scans ARP/NSD for the reachable PC IP, shows a 1-tap **Connect over USB Tethering (5ms Ultra-Low)** card, and adds a **USB Tethering Settings** shortcut.
- **Two-Stage Release Pipeline:** Publishes `.apk` and `.AppImage` first, then builds and attaches `.deb`, `.rpm`, `.exe`, and `.msi`.

## [0.1.1] - 2026-12-29

### Fixed
- **Automatic Phone-Only Virtual Speaker Routing:** Selecting `SoundDrop Virtual Speaker (Phone Only)` or clicking `+ Phone-Only Virtual Speaker` now automatically sets `sounddrop_speaker` as the default PipeWire/PulseAudio sink, moves active app audio streams away from the monitor speakers, and restores the previous default output when switching back or stopping SoundDrop.
- **Jitter Overflow on Out-of-Order Packets:** Signed timestamp delta calculation and clamping (`<= 500ms`) prevents massive bogus jitter values when UDP packets arrive out of order.
- **Live RTT Telemetry:** Android client now sends periodic `Ping`/`Pong` frames over the control plane and includes real `rtt_ms` in `TelemetryReport`.

## [0.1.0] - 2026-12-28

### Added
- **SDP/1 Protocol (`sounddrop-protocol`):** 20-byte binary header, ChaCha20-Poly1305 AEAD media encryption, X25519 + HKDF-SHA256 key derivation, 6-digit PIN confirmation HMAC, QR pairing URI, and length-prefixed JSON control channel.
- **Audio Engine (`sounddrop-audio`):** Low-delay Opus (`libopus` with in-band FEC & PLC) and lossless PCM16 codecs, RFC 3550 adaptive jitter buffer, lock-free L/R RMS & peak dBFS VU metering, PipeWire/PulseAudio backend with `.monitor` classification, virtual speaker & virtual mic creation, and CPAL fallback.
- **Core Runtime (`sounddrop-core`):** Session server with TCP control (`59420`), UDP LAN media (`59421`), USB-TCP media (`59422`), mDNS service advertisement (`_sounddrop._tcp.local.`), ADB `reverse` tunnel manager, and system doctor checks.
- **CLI Daemon (`sounddrop-cli`):** `serve`, `devices`, `adb`, and `doctor` commands with terminal QR code rendering.
- **Desktop App (`apps/desktop`):** Tauri v2 + React 19 + TypeScript + Tailwind CSS v4 app with system tray, grouped audio source picker, live VU meters, telemetry sparklines, USB ADB banner, QR/PIN pairing dialog, and diagnostics dialog.
- **Android App (`apps/android` + `sounddrop-android-ffi`):** Native Kotlin/Jetpack Compose Material 3 app backed by shared Rust JNI core and C++ NDK AAudio low-latency engine, Foreground Service with Wi-Fi low-latency lock, `NsdManager` discovery, USB ADB auto-probe, and bidirectional Phone → PC mic toggle.
- **Website (`apps/web`):** Production Next.js 15 App Router website with `/`, `/download`, `/docs`, and `/security`, supporting both Vercel and GitHub Pages static export.
- **CI/CD:** GitHub Actions workflows for CI verification, multi-platform release artifacts, and GitHub Pages deployment.

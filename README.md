<div align="center">

# SoundDrop

**Ultra-low-latency, end-to-end encrypted PC ↔ Android audio streaming.**

Turn your Android phone into a studio-grade wireless or USB speaker and microphone for Linux, Windows, and macOS — built from scratch in Rust, Tauri v2, Kotlin/Jetpack Compose, and NDK AAudio.

[![CI](https://github.com/Incredible-Hacker/sounddrop/actions/workflows/ci.yml/badge.svg)](https://github.com/Incredible-Hacker/sounddrop/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Website](https://img.shields.io/badge/Website-GitHub%20Pages-0ea5e9)](https://incredible-hacker.github.io/sounddrop/)

[Website](https://incredible-hacker.github.io/sounddrop/) · [Protocol Spec](docs/protocol.md) · [Architecture](docs/architecture.md) · [Deployment Guide](docs/deployment.md)

</div>

---

## Why SoundDrop?

Most PC-to-phone audio relays stream over **TCP**, causing severe latency spikes and robotic dropouts the moment a single Wi-Fi packet is lost. Many also default to capturing your webcam mic (causing screeching feedback loops) or require clumsy USB tethering setup.

**SoundDrop is engineered differently:**

- **UDP + Opus Low-Delay (or Lossless PCM16):** 5ms / 10ms / 20ms frame pacing, adaptive RFC 3550 jitter buffer, In-Band FEC, and Packet Loss Concealment (PLC). No TCP head-of-line blocking on Wi-Fi.
- **One-Click USB Mode via ADB:** Uses `adb reverse` tunnels (`tcp:59420`, `tcp:59422`) to stream directly over your USB cable with zero Wi-Fi jitter, zero tethering config, and zero firewall changes.
- **End-to-End Encrypted by Default:** Every session performs an ephemeral **X25519** ECDH handshake, derives per-direction keys via **HKDF-SHA256**, verifies trust using a **6-digit PIN / QR URI**, and encrypts every audio frame with **ChaCha20-Poly1305 AEAD**.
- **Bidirectional Audio (Speaker + Virtual Mic):**
  - **PC → Phone Speaker:** Captures system output monitors cleanly (PipeWire/PulseAudio `.monitor` sources prioritized and hardware mics clearly warned to prevent feedback loops).
  - **Phone → PC Virtual Mic:** Exposes your phone microphone as a real system input (`SoundDrop Virtual Mic`) for Discord, OBS, Zoom, and browsers.
- **Zero Cloud, Zero Telemetry:** 100% local LAN / USB peer-to-peer. Auto-discovery via mDNS (`_sounddrop._tcp.local.`).

## Architecture Overview

```
┌─────────────────────────── PC (Linux / Windows / macOS) ───────────────────────────┐
│  PipeWire / PulseAudio / CPAL                                                      │
│   ├─ Output Monitor / Virtual Speaker ──► Opus / PCM16 ──► ChaCha20-Poly1305       │
│   └─ Virtual Mic Sink  ◄── Opus / PCM16 ◄── Adaptive Jitter Buffer                 │
│                                                                                    │
│  SoundDrop Engine (Rust) + Tauri v2 Desktop App / Headless CLI (`sounddrop`)       │
│   ├─ TCP :59420  Control, X25519+PIN Pairing, Telemetry & Commands                 │
│   ├─ UDP :59421  Media Stream (LAN Wi-Fi, no head-of-line blocking)                │
│   ├─ TCP :59422  Media Stream (USB ADB reverse tunnel, sub-5ms jitter)             │
│   └─ mDNS        _sounddrop._tcp.local.                                            │
└─────────────────────────────────────┬──────────────────────────────────────────────┘
                                      │ LAN UDP or USB ADB
┌─────────────────────────────────────▼──────────────────────────────────────────────┐
│  Android App (Kotlin + Jetpack Compose Material 3 + Foreground Service)            │
│   ├─ Rust JNI Core (`libsounddrop_ffi.so`) — shared SDP/1 protocol & AEAD crypto   │
│   └─ C++ NDK AAudio Engine (`libsounddrop_aaudio.so`) — Exclusive Low-Latency I/O  │
└────────────────────────────────────────────────────────────────────────────────────┘
```

## Monorepo Layout

| Path | Description |
| --- | --- |
| `crates/sounddrop-protocol` | SDP/1 binary media header, ChaCha20-Poly1305 AEAD, X25519 + HKDF-SHA256 pairing, QR URI, JSON control frames |
| `crates/sounddrop-audio` | Opus (`libopus` low-delay + FEC + PLC) & Lossless PCM16 codecs, adaptive jitter buffer, VU metering, PulseAudio/PipeWire & CPAL backends |
| `crates/sounddrop-core` | Session engine, TCP/UDP/USB-TCP transports, mDNS discovery, ADB reverse manager, system doctor |
| `crates/sounddrop-cli` | Headless daemon & diagnostics CLI (`serve`, `devices`, `adb`, `doctor`) |
| `crates/sounddrop-android-ffi` | Rust `cdylib` (`libsounddrop_ffi.so`) JNI bridge shared with Android |
| `apps/desktop` | Tauri v2 Desktop App (React 19 + TypeScript + Tailwind CSS v4) |
| `apps/android` | Native Android App (Kotlin 2.0 + Jetpack Compose + NDK C++ AAudio) |
| `apps/web` | Production Next.js 15 website (`/`, `/download`, `/docs`, `/security`) |
| `docs/` | Protocol spec, architecture guide, and deployment instructions |

## Quickstart

### Prerequisites

- **Linux:** Rust toolchain (`rustup`), Node.js + `pnpm`, `libpipewire-0.3`, `libopus`, `libpulse`, `webkit2gtk-4.1`, `appindicator3`
- **Android (optional):** Android SDK (`platforms/android-34`, `build-tools/34.0.0`), NDK `26.3.11579264`, JDK 17, `adb`

### 1. Run the CLI Server

```bash
# Check audio devices, PipeWire health, firewall rules, and ADB status
cargo run -p sounddrop-cli -- doctor

# List grouped output monitors, virtual sinks, and microphones
cargo run -p sounddrop-cli -- devices

# Start streaming with ASCII QR code and 6-digit PIN
cargo run -p sounddrop-cli -- serve --codec opus --frame-ms 10 --bitrate 192 --usb
```

### 2. Run the Desktop App

```bash
pnpm install
pnpm desktop:build
# Or for live development:
pnpm desktop:dev
```

### 3. Build the Android APK

```bash
# Cross-compile the Rust JNI library for arm64-v8a & x86_64
# Then build the APK using JDK 17
cd apps/android
JAVA_HOME=/path/to/jdk17 ANDROID_HOME=/path/to/Android/Sdk ./gradlew assembleDebug
```

### 4. Run the Website

```bash
pnpm install
pnpm web:dev
# Static export (GitHub Pages):
pnpm web:export
```

## Firewall Setup (Linux UFW)

For **LAN Wi-Fi** streaming (restrict to your local subnet):

```bash
sudo ufw allow from 192.168.1.0/24 to any port 59420 proto tcp
sudo ufw allow from 192.168.1.0/24 to any port 59421 proto udp
sudo ufw allow in on lo to any port 59422 proto tcp
sudo ufw reload
```

> **Tip:** USB ADB mode (`sounddrop serve --usb`) forwards traffic through `adb reverse` over loopback, so no Wi-Fi firewall rule is required.

## Verification

```bash
# Rust tests & lints
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings

# Web & desktop builds
pnpm desktop:build
pnpm web:build
```

## Contributing

Contributions are welcome! Please read [CONTRIBUTING.md](CONTRIBUTING.md) before opening a pull request.

## Security

Please report security vulnerabilities responsibly as described in [SECURITY.md](SECURITY.md).

## License

Licensed under the [MIT License](LICENSE). Copyright (c) 2026 Faizan (`Incredible-Hacker`).

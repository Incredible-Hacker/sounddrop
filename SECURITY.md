# Security Policy

## Reporting a Vulnerability

If you discover a security vulnerability in SoundDrop (such as a cryptographic flaw in SDP/1, authentication bypass in PIN/QR pairing, memory safety issue in FFI/AAudio, or command injection in ADB/audio helpers), **please do not open a public GitHub issue.**

Instead, please report it privately via GitHub Security Advisories:
`https://github.com/Incredible-Hacker/sounddrop/security/advisories/new`

Include:
- Affected component and version/commit
- Minimal reproduction steps or proof of concept
- Potential impact

We aim to acknowledge reports within 72 hours and coordinate a fix before public disclosure.

## Security Architecture Summary

- **No Cloud or Telemetry:** SoundDrop operates strictly over local LAN or USB ADB. No analytics, accounts, or external servers are used.
- **Session Encryption:** Every session performs an ephemeral X25519 key exchange, authenticates with a 6-digit PIN via HMAC-SHA256 key confirmation, derives directional 256-bit keys via HKDF-SHA256, and encrypts all media packets with ChaCha20-Poly1305 AEAD using the 20-byte header as AAD.
- **Replay & Tamper Resistance:** Nonces are deterministically constructed from `(session_id, direction, seq)` and validated with AEAD tag verification. Modified packets are dropped silently.

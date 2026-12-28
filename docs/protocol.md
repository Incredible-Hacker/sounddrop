# SoundDrop Protocol Specification (SDP/1)

**Version:** 1
**Default Ports:**
- Control Plane (TCP): `59420`
- Media Plane — LAN (UDP): `59421`
- Media Plane — USB ADB (TCP): `59422`
- Discovery (mDNS): `_sounddrop._tcp.local.`

---

## 1. Control Plane (TCP `59420`)

Control messages are framed as:

```
+-----------------------+-----------------------------------+
| length (u32, BE)      | UTF-8 JSON payload (<= 65536 B)   |
+-----------------------+-----------------------------------+
```

### Handshake Sequence

1. **Client → Server:** `Hello` containing protocol version, device name, OS, ephemeral X25519 public key (32B hex), and identity fingerprint.
2. **Server → Client:** `Hello` containing server version, hostname, OS, ephemeral X25519 public key (32B hex), and identity fingerprint.
3. Both peers compute `shared_secret = X25519(priv, peer_pub)`.
4. **Client → Server:** `PairResponse` containing `HMAC-SHA256(shared_secret, "sounddrop-pin-v1:" || pin || ":" || client_pub || server_pub)`.
5. **Server → Client:** `PairChallenge` / acceptance confirming the PIN match (or error + disconnect).
6. **Client → Server:** `SessionConfig` requesting codec (`opus` | `pcm16`), frame size (`5` | `10` | `20` ms), sample rate (`48000`), channels (`2`), bitrate (`64..=256` kbps), transport (`udp` | `usb_tcp`), direction (`pc_to_phone` | `phone_to_pc` | `bidirectional`), and optional client UDP receive port.
7. **Server → Client:** `SessionReady` containing `session_id` (`u32`), negotiated `SessionConfig`, and server UDP port (for bidirectional mic stream).

### Key Derivation (HKDF-SHA256)

Using `ikm = shared_secret` and `salt = client_pub || server_pub`:
- `pc_to_phone_key = HKDF-Expand(prk, "sdp1-key-pc-to-phone", 32)`
- `phone_to_pc_key = HKDF-Expand(prk, "sdp1-key-phone-to-pc", 32)`

### Runtime Messages

- `Ping { t_us }` / `Pong { t_us }` — monotonic RTT & jitter estimation
- `TelemetryReport { buffer_ms, packet_loss_pct, jitter_ms, underruns }`
- `ControlCommand { volume, mute, disconnect }`

---

## 2. Media Plane (UDP `59421` / USB-TCP `59422`)

For UDP, each datagram is one SDP/1 packet. For USB-TCP, each packet is prefixed by a `u16` big-endian length.

### 20-Byte Packet Header (Big-Endian)

```
 0                   1                   2                   3
 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|      'S'      |      'B'      | Ver=1 | Flags |     Codec     |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                          session_id                           |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                              seq                              |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                         timestamp_us                          |
|                          (64-bit BE)                          |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                   Encrypted Payload + 16B Tag                 |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
```

- **Magic:** `0x53 0x44` (`"SD"`)
- **Version:** upper nibble of byte 2 (`0x1`)
- **Flags (lower nibble of byte 2):**
  - `0x01`: `ENCRYPTED` (ChaCha20-Poly1305 AEAD enabled)
  - `0x02`: `FEC` (payload contains Opus in-band FEC data)
  - `0x04`: `DIR_PHONE_TO_PC` (0 = PC → Phone, 1 = Phone → PC)
  - `0x08`: `SILENCE` (DTX / silence frame)
- **Codec (byte 3):**
  - `1`: Opus (`48000 Hz`, stereo, low-delay)
  - `2`: Lossless PCM16 (`48000 Hz`, stereo, little-endian `i16`)

### AEAD Construction

- **Cipher:** ChaCha20-Poly1305 (256-bit key, 96-bit nonce, 128-bit tag)
- **Nonce (12 bytes):** `session_id (4B BE) || direction_byte (1B) || 0x00 0x00 0x00 || seq (4B BE)`
- **AAD:** The exact 20-byte packet header. Any bit flipped in the header or payload fails authentication and drops the packet.

---

## 3. QR Pairing URI Format

```
sounddrop://pair?v=1&name=<hostname>&ip=<ip>&port=59420&fp=<sha256_hex>&pin=<6digits>
```

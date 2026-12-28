export default function DocsPage() {
  return (
    <div className="mx-auto max-w-4xl px-5 py-16 space-y-10">
      <div>
        <h1 className="text-3xl font-extrabold tracking-tight sm:text-4xl">Documentation</h1>
        <p className="mt-3 text-sm sm:text-base" style={{ color: "var(--muted)" }}>
          Setup guides for Linux PipeWire/PulseAudio, USB ADB mode, firewalls, and the SDP/1 wire protocol.
        </p>
      </div>

      <section className="glass-card p-6 space-y-3">
        <h2 className="text-xl font-bold">1. Preventing Microphone Feedback Loops</h2>
        <p className="text-sm leading-relaxed" style={{ color: "var(--muted)" }}>
          SoundDrop separates <strong>Output Monitors</strong> (recommended for streaming PC audio to your phone) from physical microphones.
          Always select a monitor source such as your HDMI/speaker output or <code>SoundDrop Virtual Speaker</code>.
        </p>
      </section>

      <section className="glass-card p-6 space-y-3">
        <h2 className="text-xl font-bold">2. USB Modes (USB Tethering &amp; USB ADB)</h2>
        <p className="text-sm leading-relaxed" style={{ color: "var(--muted)" }}>
          SoundDrop supports both <strong>USB Tethering</strong> (direct USB network, no Developer Options required) and <strong>USB ADB</strong> (zero firewall setup).
        </p>
        <pre className="code-block">{`# Option A: USB Tethering (turn on in Android Settings -> USB Tethering)
# SoundDrop Desktop & Android auto-detect the USB interface and IP!
# If UFW is enabled on Linux, allow the USB interface shown in SoundDrop:
sudo ufw allow in on <usb-interface> && sudo ufw reload

# Option B: USB ADB reverse tunnel (requires USB Debugging)
sounddrop adb
# Then connect to 127.0.0.1 in SoundDrop Android`}</pre>
      </section>

      <section className="glass-card p-6 space-y-3">
        <h2 className="text-xl font-bold">3. Linux Firewall (UFW) for LAN Wi-Fi</h2>
        <pre className="code-block">{`sudo ufw allow from 192.168.1.0/24 to any port 59420 proto tcp
sudo ufw allow from 192.168.1.0/24 to any port 59421 proto udp
sudo ufw allow in on lo to any port 59422 proto tcp
sudo ufw reload`}</pre>
      </section>

      <section className="glass-card p-6 space-y-3">
        <h2 className="text-xl font-bold">4. SDP/1 Packet Layout (20-byte Header)</h2>
        <pre className="code-block">{`Offset  Size  Field
0       2     Magic ("SD" = 0x53 0x44)
2       1     Version (high nibble = 1) | Flags (ENC=0x01, FEC=0x02, P2PC=0x04)
3       1     Codec (1 = Opus, 2 = PCM16)
4       4     session_id (u32 BE)
8       4     seq (u32 BE)
12      8     timestamp_us (u64 BE)
20      N+16  ChaCha20-Poly1305 ciphertext + 16B tag (header used as AAD)`}</pre>
      </section>
    </div>
  );
}

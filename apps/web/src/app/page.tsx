import Link from "next/link";
import { ArrowRight, Lock, Mic, Radio, ShieldCheck, Usb, Zap } from "lucide-react";

const FEATURES = [
  {
    icon: Zap,
    title: "Sub-15ms LAN, Sub-5ms USB",
    desc: "Streams Opus Low-Delay frames over UDP with an adaptive RFC 3550 jitter buffer, in-band FEC, and PLC — zero TCP head-of-line stalling.",
  },
  {
    icon: Usb,
    title: "One-Click USB Mode (ADB)",
    desc: "Automatic `adb reverse` tunnels eliminate Wi-Fi interference, USB tethering headaches, and firewall configuration.",
  },
  {
    icon: Lock,
    title: "End-to-End Encrypted",
    desc: "Ephemeral X25519 key exchange, HKDF-SHA256 directional keys, 6-digit PIN / QR confirmation, and ChaCha20-Poly1305 AEAD on every frame.",
  },
  {
    icon: Mic,
    title: "Bidirectional Virtual Mic",
    desc: "Turn your phone into a real system microphone (`SoundDrop Virtual Mic`) for Discord, OBS, Zoom, and browsers.",
  },
  {
    icon: ShieldCheck,
    title: "Feedback-Loop Proof",
    desc: "PipeWire and PulseAudio output monitors are prioritized and separated from physical microphones with explicit warnings.",
  },
  {
    icon: Radio,
    title: "Shared Rust Core",
    desc: "One battle-tested SDP/1 protocol, crypto, and jitter engine powers Linux/Win/Mac desktop, CLI daemon, and Android via JNI.",
  },
];

export default function HomePage() {
  return (
    <div className="mx-auto max-w-6xl px-5 py-16 md:py-24">
      {/* Hero */}
      <section className="mx-auto max-w-3xl text-center">
        <span
          className="inline-flex items-center gap-2 rounded-full border px-3.5 py-1 text-xs font-semibold"
          style={{ borderColor: "var(--border)", background: "var(--surface)", color: "var(--accent)" }}
        >
          Open Source · MIT License · SDP/1 Protocol
        </span>
        <h1 className="mt-6 text-4xl font-extrabold tracking-tight sm:text-6xl">
          Your phone as a{" "}
          <span style={{ color: "var(--accent)" }}>studio-grade</span> speaker &amp; mic.
        </h1>
        <p className="mt-5 text-base leading-relaxed sm:text-lg" style={{ color: "var(--muted)" }}>
          SoundDrop streams crystal-clear PC audio to Android over UDP + Opus or one-click USB ADB —
          fully end-to-end encrypted, zero cloud servers, and built in Rust, Tauri v2, and native AAudio.
        </p>
        <div className="mt-8 flex flex-wrap justify-center gap-3">
          <Link
            href="/download"
            className="inline-flex items-center gap-2 rounded-full px-6 py-3 text-sm font-semibold text-white transition hover:opacity-90"
            style={{ background: "var(--accent)" }}
          >
            Download v0.1.2 <ArrowRight className="h-4 w-4" />
          </Link>
          <a
            href="https://github.com/Incredible-Hacker/sounddrop"
            target="_blank"
            rel="noreferrer"
            className="glass-card inline-flex items-center gap-2 rounded-full px-6 py-3 text-sm font-semibold transition hover:opacity-85"
          >
            View on GitHub
          </a>
        </div>
      </section>

      {/* Latency Comparison */}
      <section className="glass-card mt-16 p-6 md:p-8">
        <h2 className="text-xl font-bold tracking-tight">Why UDP + Opus &amp; USB ADB beat TCP relays</h2>
        <p className="mt-1 text-sm" style={{ color: "var(--muted)" }}>
          Typical end-to-end latency on a 2.4 GHz home Wi-Fi network vs direct USB cable.
        </p>
        <div className="mt-6 space-y-4">
          {[
            { label: "SoundDrop USB ADB (PCM16 / 5ms)", ms: "~4 ms", pct: "8%", color: "#10b981" },
            { label: "SoundDrop LAN UDP (Opus Low-Delay / 10ms)", ms: "~14 ms", pct: "22%", color: "#38bdf8" },
            { label: "Traditional TCP Audio Relays (2.4 GHz Wi-Fi)", ms: "65–140 ms", pct: "88%", color: "#f59e0b" },
          ].map((row) => (
            <div key={row.label}>
              <div className="mb-1.5 flex justify-between text-xs font-medium">
                <span>{row.label}</span>
                <span className="font-mono font-semibold">{row.ms}</span>
              </div>
              <div className="h-3 overflow-hidden rounded-full" style={{ background: "var(--surface-alt)" }}>
                <div className="h-full rounded-full" style={{ width: row.pct, background: row.color }} />
              </div>
            </div>
          ))}
        </div>
      </section>

      {/* Feature Grid */}
      <section className="mt-16">
        <h2 className="text-center text-2xl font-bold tracking-tight">Engineered for daily production use</h2>
        <div className="mt-8 grid gap-5 md:grid-cols-2 lg:grid-cols-3">
          {FEATURES.map(({ icon: Icon, title, desc }) => (
            <div key={title} className="glass-card p-6">
              <div
                className="mb-4 flex h-10 w-10 items-center justify-center rounded-xl"
                style={{
                  background: "color-mix(in srgb, var(--accent) 14%, transparent)",
                  color: "var(--accent)",
                }}
              >
                <Icon className="h-5 w-5" />
              </div>
              <h3 className="text-base font-semibold">{title}</h3>
              <p className="mt-2 text-sm leading-relaxed" style={{ color: "var(--muted)" }}>
                {desc}
              </p>
            </div>
          ))}
        </div>
      </section>

      {/* Quickstart */}
      <section className="glass-card mt-16 p-6 md:p-8">
        <h2 className="text-xl font-bold tracking-tight">Quickstart in 30 seconds</h2>
        <pre className="code-block mt-4">{`# 1. Check PipeWire outputs, Opus codec, firewall & USB ADB
cargo run -p sounddrop-cli -- doctor

# 2. List clean output monitors (no webcam feedback loops)
cargo run -p sounddrop-cli -- devices

# 3. Start streaming with terminal QR code, PIN, and USB ADB bridge
cargo run -p sounddrop-cli -- serve --codec opus --frame-ms 10 --usb`}</pre>
      </section>
    </div>
  );
}

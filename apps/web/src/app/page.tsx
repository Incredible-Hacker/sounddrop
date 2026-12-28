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
    title: "USB Tethering & USB ADB",
    desc: "Auto-detects USB tethering interfaces with direct QR pairing, plus one-click `adb reverse` tunnels with zero firewall config.",
  },
  {
    icon: Lock,
    title: "End-to-End Encrypted",
    desc: "Ephemeral X25519 key exchange, HKDF-SHA256 directional keys, 6-digit PIN / QR confirmation, and ChaCha20-Poly1305 AEAD on every frame.",
  },
  {
    icon: Mic,
    title: "Bidirectional Virtual Mic",
    desc: "Expose your phone as a real system microphone (`SoundDrop Virtual Mic`) for Discord, OBS, Zoom, and browsers.",
  },
  {
    icon: ShieldCheck,
    title: "Feedback-Loop Proof",
    desc: "PipeWire and PulseAudio output monitors are prioritized and isolated from physical microphones; Phone-Only mode switches sinks automatically.",
  },
  {
    icon: Radio,
    title: "Shared Rust Core",
    desc: "One battle-tested SDP/1 protocol, crypto, and jitter engine powers Linux/Windows desktop, CLI daemon, and Android via JNI.",
  },
];

export default function HomePage() {
  return (
    <div className="mx-auto max-w-5xl px-5 py-16 md:py-22">
      {/* Hero */}
      <section className="mx-auto max-w-2xl text-center">
        <span
          className="inline-flex items-center gap-2 rounded-full border px-3 py-1 font-mono text-[11px] font-medium"
          style={{ borderColor: "var(--border-strong)", background: "var(--surface)", color: "var(--accent)" }}
        >
          Open Source · MIT · SDP/1 Protocol
        </span>
        <h1 className="mt-6 text-4xl font-semibold tracking-tight sm:text-5xl">
          Your phone as a studio-grade PC speaker &amp; mic.
        </h1>
        <p className="mt-4 text-sm leading-relaxed sm:text-base" style={{ color: "var(--muted)" }}>
          Quiet, fast, and end-to-end encrypted audio streaming over UDP + Opus, USB Tethering, or USB ADB — zero cloud servers, zero telemetry.
        </p>
        <div className="mt-7 flex flex-wrap justify-center gap-2.5">
          <Link
            href="/download"
            className="inline-flex h-9 items-center gap-2 rounded-md px-5 text-xs font-medium text-white transition hover:opacity-90"
            style={{ background: "var(--accent-fill)" }}
          >
            Download v0.2.0 <ArrowRight className="h-3.5 w-3.5" />
          </Link>
          <a
            href="https://github.com/Incredible-Hacker/sounddrop"
            target="_blank"
            rel="noreferrer"
            className="glass-card inline-flex h-9 items-center gap-2 rounded-md px-5 text-xs font-medium transition hover:opacity-85"
          >
            View on GitHub
          </a>
        </div>
      </section>

      {/* Latency Comparison */}
      <section className="glass-card mt-14 p-6">
        <div className="flex flex-wrap items-baseline justify-between gap-2">
          <h2 className="text-base font-semibold tracking-tight">Latency comparison</h2>
          <span className="font-mono text-[11px]" style={{ color: "var(--muted)" }}>
            2.4 GHz Wi-Fi vs direct USB
          </span>
        </div>
        <div className="mt-5 space-y-3.5">
          {[
            { label: "SoundDrop USB (Tethering / ADB, 5ms)", ms: "~4 ms", pct: "8%", color: "var(--emerald)" },
            { label: "SoundDrop LAN UDP (Opus Low-Delay, 10ms)", ms: "~14 ms", pct: "22%", color: "var(--accent)" },
            { label: "Traditional TCP Audio Relays (Wi-Fi)", ms: "65–140 ms", pct: "88%", color: "var(--amber)" },
          ].map((row) => (
            <div key={row.label}>
              <div className="mb-1.5 flex justify-between text-xs">
                <span style={{ color: "var(--text-secondary)" }}>{row.label}</span>
                <span className="font-mono font-medium">{row.ms}</span>
              </div>
              <div className="h-2 overflow-hidden rounded-full" style={{ background: "var(--surface-raised)" }}>
                <div className="h-full rounded-full" style={{ width: row.pct, background: row.color }} />
              </div>
            </div>
          ))}
        </div>
      </section>

      {/* Feature Grid */}
      <section className="mt-14">
        <h2 className="text-lg font-semibold tracking-tight">Engineered for daily production use</h2>
        <div className="mt-5 grid gap-4 md:grid-cols-2 lg:grid-cols-3">
          {FEATURES.map(({ icon: Icon, title, desc }) => (
            <div key={title} className="glass-card p-5">
              <div
                className="mb-3 flex h-8 w-8 items-center justify-center rounded-md"
                style={{ background: "var(--accent-soft)", color: "var(--accent)" }}
              >
                <Icon className="h-4 w-4" />
              </div>
              <h3 className="text-sm font-semibold">{title}</h3>
              <p className="mt-1.5 text-xs leading-relaxed" style={{ color: "var(--muted)" }}>
                {desc}
              </p>
            </div>
          ))}
        </div>
      </section>

      {/* Quickstart */}
      <section className="glass-card mt-14 p-6">
        <h2 className="text-base font-semibold tracking-tight">Quickstart</h2>
        <pre className="code-block mt-3">{`# Check PipeWire outputs, Opus codec, firewall, USB Tethering & ADB
cargo run -p sounddrop-cli -- doctor

# Start streaming with terminal QR code, PIN, and USB ADB bridge
cargo run -p sounddrop-cli -- serve --codec opus --frame-ms 10 --usb`}</pre>
      </section>
    </div>
  );
}

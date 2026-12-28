import { KeyRound, ShieldCheck, WifiOff } from "lucide-react";

export default function SecurityPage() {
  return (
    <div className="mx-auto max-w-4xl px-5 py-16 space-y-8">
      <div>
        <h1 className="text-3xl font-extrabold tracking-tight sm:text-4xl">Security Architecture</h1>
        <p className="mt-3 text-sm sm:text-base" style={{ color: "var(--muted)" }}>
          Local network audio is sensitive — your music, calls, and microphone deserve real authenticated encryption.
        </p>
      </div>

      <div className="grid gap-5 md:grid-cols-3">
        {[
          {
            icon: KeyRound,
            title: "X25519 + HKDF-SHA256",
            desc: "Every session generates fresh ephemeral Diffie-Hellman keypairs and derives independent 256-bit keys for each audio direction.",
          },
          {
            icon: ShieldCheck,
            title: "ChaCha20-Poly1305 AEAD",
            desc: "Every media packet is encrypted and authenticated with its 20-byte header bound as Additional Authenticated Data (AAD).",
          },
          {
            icon: WifiOff,
            title: "Zero Cloud & Telemetry",
            desc: "No accounts, analytics, STUN/TURN servers, or third-party relays. Audio never leaves your LAN or USB cable.",
          },
        ].map(({ icon: Icon, title, desc }) => (
          <div key={title} className="glass-card p-6">
            <Icon className="mb-3 h-6 w-6" style={{ color: "var(--emerald)" }} />
            <h2 className="text-sm font-bold">{title}</h2>
            <p className="mt-2 text-xs leading-relaxed" style={{ color: "var(--muted)" }}>
              {desc}
            </p>
          </div>
        ))}
      </div>

      <section className="glass-card p-6 space-y-3">
        <h2 className="text-lg font-bold">PIN Confirmation &amp; Replay Protection</h2>
        <p className="text-sm leading-relaxed" style={{ color: "var(--muted)" }}>
          During pairing, the client proves knowledge of the 6-digit PIN (or QR URI) using an HMAC-SHA256 over the
          ephemeral X25519 shared secret and both public keys. Media nonces are deterministically constructed from
          <code> session_id || direction || seq</code>, preventing cross-session replay and tampering.
        </p>
      </section>
    </div>
  );
}

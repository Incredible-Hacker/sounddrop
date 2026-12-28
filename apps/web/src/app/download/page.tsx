import { Download, Monitor, Smartphone, Terminal } from "lucide-react";

const RELEASE_URL = "https://github.com/Incredible-Hacker/sounddrop/releases/latest";

export default function DownloadPage() {
  return (
    <div className="mx-auto max-w-5xl px-5 py-16">
      <h1 className="text-3xl font-extrabold tracking-tight sm:text-4xl">Download SoundDrop</h1>
      <p className="mt-3 text-sm sm:text-base" style={{ color: "var(--muted)" }}>
        Prebuilt desktop apps, headless CLI binaries, and Android APKs are built automatically via GitHub Actions with SHA-256 verification.
      </p>

      <div className="mt-10 grid gap-5 md:grid-cols-2">
        <div className="glass-card p-6">
          <div className="flex items-center gap-3">
            <Monitor className="h-6 w-6" style={{ color: "var(--accent)" }} />
            <div>
              <h2 className="font-semibold">Desktop (Linux / Windows / macOS)</h2>
              <p className="text-xs" style={{ color: "var(--muted)" }}>Tauri v2 · System Tray · Live Telemetry</p>
            </div>
          </div>
          <ul className="mt-4 space-y-1.5 text-sm" style={{ color: "var(--muted)" }}>
            <li>• Linux: `.AppImage` and `.deb` (PipeWire &amp; PulseAudio native)</li>
            <li>• Windows: `.msi` / `.exe` installer</li>
            <li>• macOS: `.dmg` universal bundle</li>
          </ul>
          <a
            href={RELEASE_URL}
            target="_blank"
            rel="noreferrer"
            className="mt-5 inline-flex items-center gap-2 rounded-xl px-4 py-2 text-xs font-semibold text-white"
            style={{ background: "var(--accent)" }}
          >
            <Download className="h-4 w-4" /> Get Desktop Release
          </a>
        </div>

        <div className="glass-card p-6">
          <div className="flex items-center gap-3">
            <Smartphone className="h-6 w-6" style={{ color: "var(--emerald)" }} />
            <div>
              <h2 className="font-semibold">Android (API 26+)</h2>
              <p className="text-xs" style={{ color: "var(--muted)" }}>Kotlin + Compose · NDK AAudio Exclusive Mode</p>
            </div>
          </div>
          <ul className="mt-4 space-y-1.5 text-sm" style={{ color: "var(--muted)" }}>
            <li>• `arm64-v8a` &amp; `x86_64` native Rust + C++ AAudio libs</li>
            <li>• Background foreground service with Wi-Fi low-latency lock</li>
            <li>• Automatic USB ADB tunnel detection</li>
          </ul>
          <a
            href={RELEASE_URL}
            target="_blank"
            rel="noreferrer"
            className="mt-5 inline-flex items-center gap-2 rounded-xl px-4 py-2 text-xs font-semibold text-white"
            style={{ background: "var(--emerald)" }}
          >
            <Download className="h-4 w-4" /> Get Android APK
          </a>
        </div>
      </div>

      <section className="glass-card mt-8 p-6">
        <div className="flex items-center gap-2 font-semibold">
          <Terminal className="h-5 w-5" />
          Install via CLI or ADB
        </div>
        <pre className="code-block mt-4">{`# Install Android APK over USB
adb install -r sounddrop-android.apk

# Build & run desktop or CLI from source
git clone https://github.com/Incredible-Hacker/sounddrop.git
cd sounddrop
cargo build --release -p sounddrop-cli`}</pre>
      </section>
    </div>
  );
}

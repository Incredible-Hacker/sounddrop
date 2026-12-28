import { listen } from "@tauri-apps/api/event";
import {
  Activity,
  Copy,
  Cpu,
  Lock,
  Mic,
  Moon,
  Play,
  QrCode,
  RefreshCw,
  ShieldCheck,
  Smartphone,
  Speaker,
  Square,
  Stethoscope,
  Sun,
  Usb,
  Volume2,
  VolumeX,
  Wifi,
  X,
} from "lucide-react";
import QRCode from "qrcode";
import { useCallback, useEffect, useState } from "react";
import {
  getStatus,
  hasTauriRuntime,
  listAudioDevices,
  regeneratePin,
  runDoctor,
  selectDevice,
  setMute,
  setVolume,
  setupAdbUsb,
  startServer,
  stopServer,
  toggleVirtualMic,
  toggleVirtualSpeaker,
  updateStreamConfig,
} from "./api";
import { NativeDialog } from "./components/NativeDialog";
import { ToastStack, type ToastItem, type ToastTone } from "./components/ToastStack";
import type {
  AdbDevice,
  AudioDeviceInfo,
  AudioLevels,
  Codec,
  DoctorReport,
  EngineStatus,
  PairingInfo,
  PeerInfo,
  TelemetrySnapshot,
  UsbTetherInterface,
} from "./types";

const APP_VERSION = "0.2.0";

function dbToPercent(db: number): number {
  return Math.max(0, Math.min(100, ((db + 60) / 60) * 100));
}

function shortSourceName(name: string): string {
  return name.replace("High Definition Audio Controller ", "").replace("Digital Stereo ", "");
}

export default function App() {
  const [status, setStatus] = useState<EngineStatus | null>(null);
  const [devices, setDevices] = useState<AudioDeviceInfo[]>([]);
  const [levels, setLevels] = useState<AudioLevels>({
    left_rms_db: -60,
    right_rms_db: -60,
    left_peak_db: -60,
    right_peak_db: -60,
    clipping: false,
  });
  const [telemetry, setTelemetry] = useState<TelemetrySnapshot>({
    active_peers: 0,
    rtt_ms: 0,
    jitter_ms: 0,
    packet_loss_pct: 0,
    buffer_ms: 0,
    bitrate_kbps: 0,
    packets_sent: 0,
    bytes_sent: 0,
    underruns: 0,
  });
  const [jitterHistory, setJitterHistory] = useState<number[]>(() => Array(28).fill(0));
  const [toasts, setToasts] = useState<ToastItem[]>([]);
  const [qrSvg, setQrSvg] = useState<string>("");
  const [doctor, setDoctor] = useState<DoctorReport | null>(null);
  const [showInputs, setShowInputs] = useState(false);
  const [qrMode, setQrMode] = useState<"lan" | "usb_tether">("lan");
  const [pairOpen, setPairOpen] = useState(false);
  const [doctorOpen, setDoctorOpen] = useState(false);
  const [theme, setTheme] = useState<"dark" | "light">(() =>
    typeof document !== "undefined" && document.documentElement.getAttribute("data-theme") === "light"
      ? "light"
      : "dark"
  );

  const pushToast = useCallback((message: string, tone: ToastTone = "info") => {
    const id = Date.now() + Math.floor(Math.random() * 1000);
    setToasts((prev) => [...prev.slice(-3), { id, tone, message }]);
    window.setTimeout(() => {
      setToasts((prev) => prev.filter((t) => t.id !== id));
    }, 3200);
  }, []);

  const dismissToast = useCallback((id: number) => {
    setToasts((prev) => prev.filter((t) => t.id !== id));
  }, []);

  const toggleTheme = useCallback(() => {
    const next = theme === "dark" ? "light" : "dark";
    document.documentElement.setAttribute("data-theme-switching", "1");
    document.documentElement.setAttribute("data-theme", next);
    const meta = document.querySelector('meta[name="color-scheme"]');
    if (meta) meta.setAttribute("content", next);
    try {
      localStorage.setItem("sounddrop-theme", next);
    } catch {
      // ignore
    }
    setTheme(next);
    window.requestAnimationFrame(() => {
      document.documentElement.removeAttribute("data-theme-switching");
    });
  }, [theme]);

  useEffect(() => {
    (async () => {
      const [s, d] = await Promise.all([getStatus(), listAudioDevices()]);
      setStatus(s);
      setDevices(d);
    })();
  }, []);

  useEffect(() => {
    if (!hasTauriRuntime()) return;
    const unsubs: Array<() => void> = [];
    Promise.all([
      listen<TelemetrySnapshot>("sounddrop://telemetry", (e) => {
        setTelemetry(e.payload);
        setJitterHistory((prev) => [...prev.slice(-27), e.payload.jitter_ms]);
      }),
      listen<AudioLevels>("sounddrop://levels", (e) => setLevels(e.payload)),
      listen<PeerInfo[]>("sounddrop://peers", (e) =>
        setStatus((prev) => (prev ? { ...prev, peers: e.payload } : prev))
      ),
      listen<AdbDevice[]>("sounddrop://adb", (e) =>
        setStatus((prev) => (prev ? { ...prev, adb_devices: e.payload } : prev))
      ),
      listen<UsbTetherInterface[]>("sounddrop://usb-tether", (e) =>
        setStatus((prev) => (prev ? { ...prev, usb_tether_interfaces: e.payload } : prev))
      ),
      listen<PairingInfo>("sounddrop://pairing", (e) =>
        setStatus((prev) => (prev ? { ...prev, pairing: e.payload } : prev))
      ),
    ]).then((fns) => unsubs.push(...fns));
    return () => {
      for (const fn of unsubs) fn();
    };
  }, []);

  useEffect(() => {
    const uri =
      qrMode === "usb_tether" && status?.pairing.usb_tether_uri
        ? status.pairing.usb_tether_uri
        : status?.pairing.uri;
    if (!uri) return;
    QRCode.toString(uri, { type: "svg", margin: 1, width: 204 })
      .then(setQrSvg)
      .catch(() => setQrSvg(""));
  }, [qrMode, status?.pairing.uri, status?.pairing.usb_tether_uri]);

  const handleToggleServer = async () => {
    if (!status || !hasTauriRuntime()) return;
    try {
      const next = status.running ? await stopServer() : await startServer();
      setStatus(next);
      pushToast(next.running ? "Server listening" : "Server stopped", "success");
    } catch (e) {
      pushToast(String(e), "error");
    }
  };

  const handleSelectDevice = async (deviceId: string) => {
    try {
      const next = await selectDevice(deviceId);
      setStatus(next);
      pushToast(
        deviceId === "sounddrop_speaker.monitor" ? "Phone-Only sink active" : "Source switched",
        "success"
      );
    } catch (e) {
      pushToast(String(e), "error");
    }
  };

  const handleConfigChange = async (patch: Partial<EngineStatus["config"]>) => {
    if (!status) return;
    try {
      const next = await updateStreamConfig({ ...status.config, ...patch });
      setStatus(next);
    } catch (e) {
      pushToast(String(e), "error");
    }
  };

  const handleVirtualSpeaker = async () => {
    try {
      await toggleVirtualSpeaker();
      const [s, d] = await Promise.all([getStatus(), listAudioDevices()]);
      setStatus(s);
      setDevices(d);
      pushToast("OS output routed to sounddrop_speaker", "success");
    } catch (e) {
      pushToast(String(e), "error");
    }
  };

  const handleVirtualMic = async () => {
    try {
      await toggleVirtualMic();
      const s = await getStatus();
      setStatus(s);
      pushToast("SoundDrop Virtual Mic created", "success");
    } catch (e) {
      pushToast(String(e), "error");
    }
  };

  const handleSetupUsb = async (serial?: string) => {
    try {
      const list = await setupAdbUsb(serial);
      const s = await getStatus();
      setStatus(s);
      pushToast(`ADB reverse active: ${list.join(", ")}`, "success");
    } catch (e) {
      pushToast(String(e), "error");
    }
  };

  const openDoctor = async () => {
    setDoctorOpen(true);
    try {
      const r = await runDoctor();
      setDoctor(r);
    } catch (e) {
      pushToast(String(e), "error");
    }
  };

  const copyText = (value: string, label: string) => {
    navigator.clipboard?.writeText(value).catch(() => {});
    pushToast(`Copied ${label}`, "success");
  };

  const outputDevices = devices.filter((d) => d.kind === "output_monitor" || d.kind === "virtual_sink");
  const micDevices = devices.filter((d) => d.kind === "input_mic");
  const visibleSources = showInputs ? [...outputDevices, ...micDevices] : outputDevices;
  const activeSource =
    devices.find((d) => d.id === status?.config.device_id) ??
    outputDevices.find((d) => d.is_default) ??
    outputDevices[0] ??
    null;

  const usbTethers = status?.usb_tether_interfaces ?? [];
  const adbDevices = status?.adb_devices.filter((d) => d.state === "device") ?? [];
  const peers = status?.peers ?? [];
  const primaryPeer = peers[0] ?? null;
  const isRunning = status?.running ?? false;
  const hasLossWarn = telemetry.packet_loss_pct >= 1.0;
  const maxJitter = Math.max(8, ...jitterHistory);

  const transportTitle = primaryPeer
    ? primaryPeer.transport === "usb_tcp"
      ? "USB ADB Tunnel"
      : usbTethers.some((u) => primaryPeer.addr.startsWith(u.ip.split(".").slice(0, 3).join(".")))
        ? "USB Tethering"
        : "LAN UDP"
    : usbTethers.length > 0
      ? "USB Tethering Ready"
      : adbDevices.length > 0
        ? "USB ADB Ready"
        : "LAN UDP";

  return (
    <div className="flex h-full w-full flex-col overflow-hidden" style={{ backgroundColor: "var(--surface-0)" }}>
      {/* Top operational toolbar — Veritron style */}
      <header
        className="flex h-12 shrink-0 items-center justify-between gap-2 border-b px-3 select-none"
        style={{ backgroundColor: "var(--surface-0)", borderColor: "var(--border-hairline)" }}
      >
        <div className="flex min-w-0 items-center gap-2">
          <div className="flex items-center gap-2 pr-1">
            <svg width="20" height="20" viewBox="0 0 24 24" fill="none" aria-hidden="true">
              <rect width="24" height="24" rx="5" fill="var(--accent-fill)" />
              <rect x="6" y="10" width="2.4" height="4" rx="1.2" fill="#fff" />
              <rect x="10.8" y="6.5" width="2.4" height="11" rx="1.2" fill="#fff" />
              <rect x="15.6" y="8.5" width="2.4" height="7" rx="1.2" fill="#fff" />
            </svg>
            <span className="text-[13px] font-semibold tracking-tight">SoundDrop</span>
          </div>

          <div
            className="hidden h-8 items-center gap-2 rounded-md border px-2.5 text-[11px] sm:inline-flex"
            style={{ backgroundColor: "var(--surface-1)", borderColor: "var(--border-strong)" }}
          >
            <span
              className="h-1.5 w-1.5 rounded-full"
              style={{
                backgroundColor: primaryPeer
                  ? "var(--signal)"
                  : isRunning
                    ? "var(--emerald)"
                    : "var(--text-muted)",
              }}
            />
            <span className="font-mono tabular-nums" style={{ color: "var(--text-primary)" }}>
              {status ? `${status.pairing.ip}:${status.config.control_port}` : "127.0.0.1:59420"}
            </span>
          </div>

          <div
            className="hidden h-8 items-center gap-2 rounded-md border px-2.5 text-[11px] md:inline-flex"
            style={{ backgroundColor: "var(--surface-1)", borderColor: "var(--border-strong)", color: "var(--text-secondary)" }}
          >
            <Speaker className="h-3.5 w-3.5" style={{ color: "var(--text-muted)" }} />
            <span className="max-w-[200px] truncate">
              {activeSource ? shortSourceName(activeSource.name) : "No output source"}
            </span>
          </div>

          <div
            className="hidden h-8 items-center gap-1.5 rounded-md border px-2.5 font-mono text-[11px] lg:inline-flex"
            style={{ backgroundColor: "var(--surface-1)", borderColor: "var(--border-strong)", color: "var(--text-secondary)" }}
          >
            <span>{(status?.config.codec ?? "opus").toUpperCase()}</span>
            <span style={{ color: "var(--text-muted)" }}>·</span>
            <span>{status?.config.frame_ms ?? 10}ms</span>
            <span style={{ color: "var(--text-muted)" }}>·</span>
            <span>48 kHz</span>
          </div>
        </div>

        <div className="flex shrink-0 items-center gap-1.5">
          <button
            type="button"
            onClick={() => setShowInputs((v) => !v)}
            className="btn-secondary hidden sm:inline-flex"
            style={{ color: showInputs ? "var(--signal)" : "var(--text-secondary)" }}
            title="Toggle physical microphone inputs"
          >
            {showInputs ? "Inputs shown" : "Inputs hidden"}
          </button>

          <button type="button" onClick={openDoctor} className="icon-btn border border-transparent hover:border-[var(--border-strong)]" title="System Doctor" aria-label="System Doctor">
            <Stethoscope className="h-4 w-4" />
          </button>

          <button type="button" onClick={() => setPairOpen(true)} className="icon-btn border border-transparent hover:border-[var(--border-strong)]" title="Pair QR / PIN" aria-label="Pair QR / PIN">
            <QrCode className="h-4 w-4" />
          </button>

          <button
            type="button"
            onClick={toggleTheme}
            className="icon-btn border border-transparent hover:border-[var(--border-strong)]"
            title={`Switch to ${theme === "dark" ? "light" : "dark"} theme`}
            aria-label={`Switch to ${theme === "dark" ? "light" : "dark"} theme`}
          >
            {theme === "dark" ? <Sun className="h-4 w-4" /> : <Moon className="h-4 w-4" />}
          </button>

          <button type="button" onClick={handleToggleServer} className={isRunning ? "btn-danger" : "btn-primary"}>
            {isRunning ? (
              <>
                <Square className="h-3 w-3 fill-current" />
                Stop
              </>
            ) : (
              <>
                <Play className="h-3 w-3 fill-current" />
                Start
              </>
            )}
          </button>
        </div>
      </header>

      {/* Main Two-Pane Veritron Split */}
      <div className="flex min-h-0 flex-1 overflow-hidden">
        {/* Left Main Workspace */}
        <main className="flex min-w-0 flex-1 flex-col gap-3 overflow-y-auto p-3.5">
          {/* 4-column flat KPI strip */}
          <section className="grid grid-cols-2 gap-2.5 lg:grid-cols-4" aria-label="Live metrics">
            <div className="panel px-4 py-3">
              <div className="text-[10px] font-medium tracking-[0.06em] uppercase" style={{ color: "var(--text-muted)" }}>
                Round-trip RTT
              </div>
              <div className="mt-1.5 font-mono text-[26px] leading-none font-normal tabular-nums">
                {telemetry.rtt_ms.toFixed(1)}
                <span className="ml-1 text-xs" style={{ color: "var(--text-muted)" }}>ms</span>
              </div>
              <div className="mt-2 text-[11px]" style={{ color: "var(--text-muted)" }}>
                {primaryPeer ? primaryPeer.addr : "No active peer"}
              </div>
            </div>

            <div className="panel px-4 py-3">
              <div className="text-[10px] font-medium tracking-[0.06em] uppercase" style={{ color: "var(--text-muted)" }}>
                Jitter (RFC 3550)
              </div>
              <div
                className="mt-1.5 font-mono text-[26px] leading-none font-normal tabular-nums"
                style={{ color: telemetry.jitter_ms > 20 ? "var(--signal)" : "var(--text-primary)" }}
              >
                {telemetry.jitter_ms.toFixed(1)}
                <span className="ml-1 text-xs" style={{ color: "var(--text-muted)" }}>ms</span>
              </div>
              <div className="mt-2 text-[11px]" style={{ color: "var(--text-muted)" }}>
                Buffer {telemetry.buffer_ms.toFixed(0)} ms
              </div>
            </div>

            <div className="panel px-4 py-3">
              <div className="text-[10px] font-medium tracking-[0.06em] uppercase" style={{ color: "var(--text-muted)" }}>
                Packet Loss
              </div>
              <div
                className="mt-1.5 font-mono text-[26px] leading-none font-normal tabular-nums"
                style={{ color: hasLossWarn ? "var(--signal)" : "var(--text-primary)" }}
              >
                {telemetry.packet_loss_pct.toFixed(1)}
                <span className="ml-0.5 text-xs" style={{ color: "var(--text-muted)" }}>%</span>
              </div>
              <div className="mt-2 text-[11px]" style={{ color: "var(--text-muted)" }}>
                {telemetry.underruns} underruns
              </div>
            </div>

            <div className="panel px-4 py-3">
              <div className="text-[10px] font-medium tracking-[0.06em] uppercase" style={{ color: "var(--text-muted)" }}>
                Stream Bitrate
              </div>
              <div className="mt-1.5 font-mono text-[26px] leading-none font-normal tabular-nums">
                {telemetry.bitrate_kbps.toFixed(0)}
                <span className="ml-1 text-xs" style={{ color: "var(--text-muted)" }}>kbps</span>
              </div>
              <div className="mt-2 text-[11px]" style={{ color: "var(--text-muted)" }}>
                {telemetry.packets_sent.toLocaleString()} packets sent
              </div>
            </div>
          </section>

          {/* Primary Focal Panel — Signal Map (Dot-grid topology) */}
          <section className="panel flex min-h-[340px] flex-1 flex-col overflow-hidden">
            <div
              className="flex flex-wrap items-center justify-between gap-2 border-b px-4 py-2.5"
              style={{ borderColor: "var(--border-hairline)" }}
            >
              <div>
                <h2 className="flex items-center gap-2 text-[13px] font-semibold">
                  <Activity className="h-3.5 w-3.5" style={{ color: "var(--text-muted)" }} />
                  Signal map
                </h2>
                <p className="text-[11px]" style={{ color: "var(--text-muted)" }}>
                  {isRunning ? "Live SDP/1 pipeline" : "Server stopped"} · {outputDevices.length} output monitors ·{" "}
                  {peers.length} connected
                </p>
              </div>
              <div className="flex items-center gap-3 text-[11px]" style={{ color: "var(--text-muted)" }}>
                <span className="inline-flex items-center gap-1.5">
                  <span className="h-2 w-2 rounded-full" style={{ backgroundColor: "var(--signal)" }} />
                  Active signal
                </span>
                <span className="inline-flex items-center gap-1.5">
                  <span className="h-px w-3" style={{ backgroundColor: "var(--border-control)" }} />
                  Encrypted link
                </span>
              </div>
            </div>

            <div className="signal-canvas relative flex flex-1 flex-col justify-between p-6">
              {/* SVG connector curves behind the 4 nodes */}
              <div className="relative grid flex-1 grid-cols-1 items-center gap-5 md:grid-cols-2 xl:grid-cols-4">
                <svg
                  className="pointer-events-none absolute inset-0 hidden h-full w-full xl:block"
                  viewBox="0 0 1000 220"
                  preserveAspectRatio="none"
                  aria-hidden="true"
                >
                  {[
                    "M 230 110 C 265 110, 265 110, 270 110",
                    "M 480 110 C 515 110, 515 110, 520 110",
                    "M 730 110 C 765 110, 765 110, 770 110",
                  ].map((d, i) => (
                    <path
                      key={i}
                      d={d}
                      fill="none"
                      stroke={primaryPeer ? "var(--signal)" : "var(--border-strong)"}
                      strokeOpacity={primaryPeer ? 0.55 : 0.8}
                      strokeWidth="1.5"
                      strokeDasharray={primaryPeer ? undefined : "4 4"}
                    />
                  ))}
                </svg>

                {/* Node 01: Audio Source */}
                <button
                  type="button"
                  onClick={handleVirtualSpeaker}
                  className="signal-node relative z-10 p-3.5 text-left"
                  data-active={isRunning && levels.left_rms_db > -55}
                >
                  <div className="flex items-center justify-between text-[10px] tracking-[0.06em] uppercase" style={{ color: "var(--text-muted)" }}>
                    <span className="inline-flex items-center gap-1.5">
                      <Speaker className="h-3 w-3" /> Source
                    </span>
                    <span className="font-mono">01</span>
                  </div>
                  <div className="mt-2 truncate text-[13px] font-semibold">
                    {activeSource ? shortSourceName(activeSource.name) : "Unassigned"}
                  </div>
                  <div className="mt-1 font-mono text-[11px]" style={{ color: "var(--text-muted)" }}>
                    {levels.left_rms_db.toFixed(1)} / {levels.right_rms_db.toFixed(1)} dBFS
                  </div>
                  <div className="mt-2.5 flex items-center gap-1.5">
                    <span className="rounded bg-[var(--bg-subtle)] px-1.5 py-0.5 font-mono text-[10px]" style={{ color: "var(--text-secondary)" }}>
                      {status?.virtual_speaker_active ? "Phone-Only" : "Mirror"}
                    </span>
                  </div>
                </button>

                {/* Node 02: Codec & AEAD */}
                <div className="signal-node relative z-10 p-3.5" data-active={isRunning}>
                  <div className="flex items-center justify-between text-[10px] tracking-[0.06em] uppercase" style={{ color: "var(--text-muted)" }}>
                    <span className="inline-flex items-center gap-1.5">
                      <Cpu className="h-3 w-3" /> Encoder
                    </span>
                    <span className="font-mono">02</span>
                  </div>
                  <div className="mt-2 text-[13px] font-semibold">
                    {(status?.config.codec ?? "opus").toUpperCase()} · {status?.config.frame_ms ?? 10}ms
                  </div>
                  <div className="mt-1 inline-flex items-center gap-1 font-mono text-[11px]" style={{ color: "var(--text-muted)" }}>
                    <Lock className="h-3 w-3" /> ChaCha20-Poly1305
                  </div>
                  <div className="mt-2.5 flex items-center gap-1.5">
                    <span className="rounded bg-[var(--bg-subtle)] px-1.5 py-0.5 font-mono text-[10px]" style={{ color: "var(--text-secondary)" }}>
                      {status?.config.bitrate_kbps ?? 192} kbps
                    </span>
                  </div>
                </div>

                {/* Node 03: Transport */}
                <button
                  type="button"
                  onClick={() => {
                    if (usbTethers.length > 0) setQrMode("usb_tether");
                    setPairOpen(true);
                  }}
                  className="signal-node relative z-10 p-3.5 text-left"
                  data-active={usbTethers.length > 0 || adbDevices.length > 0 || !!primaryPeer}
                >
                  <div className="flex items-center justify-between text-[10px] tracking-[0.06em] uppercase" style={{ color: "var(--text-muted)" }}>
                    <span className="inline-flex items-center gap-1.5">
                      {usbTethers.length > 0 || adbDevices.length > 0 ? (
                        <Usb className="h-3 w-3" />
                      ) : (
                        <Wifi className="h-3 w-3" />
                      )}
                      Transport
                    </span>
                    <span className="font-mono">03</span>
                  </div>
                  <div className="mt-2 text-[13px] font-semibold">{transportTitle}</div>
                  <div className="mt-1 truncate font-mono text-[11px]" style={{ color: "var(--text-muted)" }}>
                    {usbTethers[0]?.ip ?? status?.pairing.ip ?? "0.0.0.0"}
                  </div>
                  <div className="mt-2.5 flex items-center gap-1.5">
                    <span className="rounded bg-[var(--bg-subtle)] px-1.5 py-0.5 font-mono text-[10px]" style={{ color: "var(--text-secondary)" }}>
                      {usbTethers.length > 0 ? usbTethers[0].interface : `UDP :${status?.config.media_udp_port ?? 59421}`}
                    </span>
                  </div>
                </button>

                {/* Node 04: Receiver */}
                <div className="signal-node relative z-10 p-3.5" data-active={!!primaryPeer}>
                  <div className="flex items-center justify-between text-[10px] tracking-[0.06em] uppercase" style={{ color: "var(--text-muted)" }}>
                    <span className="inline-flex items-center gap-1.5">
                      <Smartphone className="h-3 w-3" /> Receiver
                    </span>
                    <span className="font-mono">04</span>
                  </div>
                  <div className="mt-2 truncate text-[13px] font-semibold">
                    {primaryPeer ? primaryPeer.device_name : "Awaiting peer"}
                  </div>
                  <div className="mt-1 truncate font-mono text-[11px]" style={{ color: "var(--text-muted)" }}>
                    {primaryPeer ? `${primaryPeer.addr} · ${primaryPeer.codec.toUpperCase()}` : "Scan QR or enter PIN"}
                  </div>
                  <div className="mt-2.5 flex items-center gap-1.5">
                    <span
                      className="rounded px-1.5 py-0.5 font-mono text-[10px]"
                      style={{
                        backgroundColor: primaryPeer ? "var(--signal-soft)" : "var(--bg-subtle)",
                        color: primaryPeer ? "var(--signal)" : "var(--text-secondary)",
                      }}
                    >
                      {primaryPeer ? "AAudio Live" : "Standby"}
                    </span>
                  </div>
                </div>
              </div>

              {/* Bottom live level + jitter histogram bar */}
              <div
                className="mt-6 grid gap-4 border-t pt-3.5 md:grid-cols-2"
                style={{ borderColor: "var(--border-hairline)" }}
              >
                <div className="space-y-2">
                  <div className="flex items-center justify-between text-[10px] tracking-[0.05em] uppercase" style={{ color: "var(--text-muted)" }}>
                    <span>Output level (L / R)</span>
                    <span className="font-mono tabular-nums" style={{ color: levels.clipping ? "var(--rose)" : "var(--text-secondary)" }}>
                      {levels.clipping ? "CLIP" : `${levels.left_rms_db.toFixed(1)} / ${levels.right_rms_db.toFixed(1)} dBFS`}
                    </span>
                  </div>
                  {[levels.left_rms_db, levels.right_rms_db].map((rms, idx) => (
                    <div key={idx} className="flex items-center gap-2">
                      <span className="w-3 font-mono text-[10px]" style={{ color: "var(--text-muted)" }}>
                        {idx === 0 ? "L" : "R"}
                      </span>
                      <div className="relative h-1.5 flex-1 overflow-hidden rounded-full" style={{ backgroundColor: "var(--surface-3)" }}>
                        <div
                          className="h-full rounded-full transition-[width] duration-75"
                          style={{
                            width: `${dbToPercent(rms)}%`,
                            backgroundColor: levels.clipping ? "var(--rose)" : "var(--emerald)",
                          }}
                        />
                        <div
                          className="absolute top-0 bottom-0 w-0.5"
                          style={{
                            left: `${dbToPercent(idx === 0 ? levels.left_peak_db : levels.right_peak_db)}%`,
                            backgroundColor: "var(--text-primary)",
                          }}
                        />
                      </div>
                    </div>
                  ))}
                </div>

                <div>
                  <div className="mb-2 flex items-center justify-between text-[10px] tracking-[0.05em] uppercase" style={{ color: "var(--text-muted)" }}>
                    <span>Jitter histogram</span>
                    <span className="font-mono tabular-nums">peak {maxJitter.toFixed(0)} ms</span>
                  </div>
                  <div className="flex h-8 items-end gap-[3px]">
                    {jitterHistory.map((v, i) => (
                      <div
                        key={i}
                        className="flex-1 rounded-t-[2px]"
                        style={{
                          height: `${Math.max(8, Math.min(100, (v / maxJitter) * 100))}%`,
                          backgroundColor: v > 20 ? "var(--signal)" : "var(--border-control)",
                          opacity: v > 0 ? 0.9 : 0.35,
                        }}
                      />
                    ))}
                  </div>
                </div>
              </div>
            </div>
          </section>
        </main>

        {/* Full-Height Right Inspector Rail — Veritron `Case overview` style */}
        <aside
          aria-label="Session overview"
          className="flex w-[320px] shrink-0 flex-col overflow-y-auto border-l p-4 lg:w-[340px]"
          style={{ backgroundColor: "var(--surface-0)", borderColor: "var(--border-hairline)" }}
        >
          <div className="pb-3 border-b" style={{ borderColor: "var(--border-hairline)" }}>
            <h2 className="text-[15px] font-semibold tracking-tight">Session overview</h2>
            <p className="text-[11px]" style={{ color: "var(--text-muted)" }}>
              Sources, transports, and live controls
            </p>
          </div>

          {/* Numbered Queue: Audio Sources */}
          <div className="mt-4">
            <div className="mb-2 flex items-center justify-between">
              <span className="text-[12px] font-semibold">Audio sources</span>
              <button
                type="button"
                onClick={handleVirtualSpeaker}
                className="rounded-full border px-2 py-0.5 text-[10px] font-medium transition-colors hover:bg-[var(--bg-hover)]"
                style={{ borderColor: "var(--border-strong)", color: "var(--text-secondary)" }}
              >
                + Phone-Only
              </button>
            </div>
            <div className="space-y-1.5">
              {visibleSources.map((d, i) => {
                const selected = activeSource?.id === d.id;
                const isMic = d.kind === "input_mic";
                return (
                  <button
                    key={d.id}
                    type="button"
                    onClick={() => handleSelectDevice(d.id)}
                    className="queue-row"
                    data-selected={selected}
                  >
                    <span
                      className="mt-0.5 flex h-5 w-5 shrink-0 items-center justify-center rounded-full border font-mono text-[10px]"
                      style={{
                        borderColor: selected ? "var(--accent)" : "var(--border-strong)",
                        color: selected ? "var(--accent-text)" : "var(--text-muted)",
                      }}
                    >
                      {String(i + 1).padStart(2, "0")}
                    </span>
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center justify-between gap-2">
                        <span className="truncate text-[12px] font-medium" style={{ color: "var(--text-primary)" }}>
                          {shortSourceName(d.name)}
                        </span>
                        <span className="shrink-0 text-[10px]" style={{ color: isMic ? "var(--signal)" : "var(--text-muted)" }}>
                          {isMic ? "Mic" : d.kind === "virtual_sink" ? "Virtual" : "Monitor"}
                        </span>
                      </div>
                      <div className="mt-0.5 font-mono text-[10px]" style={{ color: "var(--text-muted)" }}>
                        {d.sample_rate} Hz · {d.channels}ch{d.is_default ? " · default" : ""}
                      </div>
                    </div>
                  </button>
                );
              })}
            </div>
          </div>

          {/* USB Bridges (Tethering & ADB) */}
          {(usbTethers.length > 0 || adbDevices.length > 0) && (
            <div className="mt-5">
              <div className="mb-2 text-[12px] font-semibold">USB bridges</div>
              <div className="space-y-1.5">
                {usbTethers.map((ut) => (
                  <div key={ut.interface} className="well p-2.5 text-[11px]">
                    <div className="flex items-center justify-between gap-2">
                      <span className="font-mono font-medium">{ut.interface} · {ut.ip}</span>
                      <span style={{ color: ut.firewall_allowed ? "var(--emerald)" : "var(--signal)" }}>
                        {ut.firewall_allowed ? "Ready" : "UFW"}
                      </span>
                    </div>
                    <div className="mt-2 flex flex-wrap gap-1.5">
                      <button type="button" onClick={() => copyText(ut.ip, "USB IP")} className="btn-secondary h-6 px-2 text-[10px]">
                        <Copy className="h-3 w-3" /> IP
                      </button>
                      {!ut.firewall_allowed && ut.firewall_command && (
                        <button
                          type="button"
                          onClick={() => copyText(ut.firewall_command!, "UFW command")}
                          className="btn-secondary h-6 px-2 text-[10px]"
                          style={{ color: "var(--signal)" }}
                        >
                          Copy UFW
                        </button>
                      )}
                      <button
                        type="button"
                        onClick={() => {
                          setQrMode("usb_tether");
                          setPairOpen(true);
                        }}
                        className="btn-primary h-6 px-2 text-[10px]"
                      >
                        USB QR
                      </button>
                    </div>
                  </div>
                ))}
                {adbDevices.map((d) => (
                  <div key={d.serial} className="well flex items-center justify-between gap-2 px-2.5 py-2 text-[11px]">
                    <div className="min-w-0">
                      <div className="truncate font-medium">{d.model}</div>
                      <div className="font-mono text-[10px]" style={{ color: "var(--text-muted)" }}>{d.serial}</div>
                    </div>
                    <button
                      type="button"
                      onClick={() => handleSetupUsb(d.serial)}
                      className="btn-secondary h-6 px-2 text-[10px]"
                      style={{ color: "var(--emerald)" }}
                    >
                      {d.tunnel_active ? "Active" : "Enable"}
                    </button>
                  </div>
                ))}
              </div>
            </div>
          )}

          {/* Engine quick chips */}
          <div className="mt-5">
            <div className="mb-2 text-[12px] font-semibold">Engine controls</div>
            <div className="flex flex-wrap gap-1.5">
              {(["opus", "pcm16"] as Codec[]).map((c) => {
                const active = status?.config.codec === c;
                return (
                  <button
                    key={c}
                    type="button"
                    onClick={() => handleConfigChange({ codec: c })}
                    className="rounded-md border px-2.5 py-1 font-mono text-[10px] font-medium transition-colors"
                    style={{
                      borderColor: active ? "var(--signal)" : "var(--border-strong)",
                      backgroundColor: active ? "var(--signal-soft)" : "var(--surface-1)",
                      color: active ? "var(--signal)" : "var(--text-secondary)",
                    }}
                  >
                    {c.toUpperCase()}
                  </button>
                );
              })}
              {[5, 10, 20].map((ms) => {
                const active = status?.config.frame_ms === ms;
                return (
                  <button
                    key={ms}
                    type="button"
                    onClick={() => handleConfigChange({ frame_ms: ms })}
                    className="rounded-md border px-2.5 py-1 font-mono text-[10px] font-medium transition-colors"
                    style={{
                      borderColor: active ? "var(--accent)" : "var(--border-strong)",
                      backgroundColor: active ? "var(--accent-soft)" : "var(--surface-1)",
                      color: active ? "var(--accent-text)" : "var(--text-secondary)",
                    }}
                  >
                    {ms}ms
                  </button>
                );
              })}
              <button
                type="button"
                onClick={handleVirtualMic}
                className="inline-flex items-center gap-1 rounded-md border px-2.5 py-1 text-[10px] font-medium"
                style={{
                  borderColor: status?.virtual_mic_active ? "var(--emerald)" : "var(--border-strong)",
                  backgroundColor: status?.virtual_mic_active ? "var(--emerald-soft)" : "var(--surface-1)",
                  color: status?.virtual_mic_active ? "var(--emerald)" : "var(--text-secondary)",
                }}
              >
                <Mic className="h-3 w-3" />
                {status?.virtual_mic_active ? "Mic on" : "Phone mic"}
              </button>
            </div>

            {status && (
              <div className="mt-3 space-y-2.5">
                <div className="flex items-center gap-2 text-[11px]">
                  <button
                    type="button"
                    onClick={() =>
                      setMute(!status.muted).then(() => setStatus({ ...status, muted: !status.muted }))
                    }
                    className="icon-btn h-6 w-6"
                    aria-label={status.muted ? "Unmute" : "Mute"}
                  >
                    {status.muted ? (
                      <VolumeX className="h-3.5 w-3.5" style={{ color: "var(--rose)" }} />
                    ) : (
                      <Volume2 className="h-3.5 w-3.5" />
                    )}
                  </button>
                  <span style={{ color: "var(--text-muted)" }}>Gain</span>
                  <input
                    type="range"
                    min={0}
                    max={150}
                    value={Math.round(status.volume * 100)}
                    onChange={(e) => {
                      const v = Number(e.target.value) / 100;
                      setStatus({ ...status, volume: v });
                      setVolume(v).catch(() => {});
                    }}
                    className="flex-1"
                  />
                  <span className="w-8 text-right font-mono text-[10px] tabular-nums">
                    {Math.round(status.volume * 100)}%
                  </span>
                </div>

                <div className="flex items-center gap-2 text-[11px]">
                  <span className="w-12" style={{ color: "var(--text-muted)" }}>Bitrate</span>
                  <input
                    type="range"
                    min={64}
                    max={256}
                    step={32}
                    value={status.config.bitrate_kbps}
                    onChange={(e) => handleConfigChange({ bitrate_kbps: Number(e.target.value) })}
                    className="flex-1"
                  />
                  <span className="w-12 text-right font-mono text-[10px] tabular-nums">
                    {status.config.bitrate_kbps}k
                  </span>
                </div>
              </div>
            )}
          </div>

          {/* Session Metadata / Coverage Table */}
          <div className="mt-auto pt-5">
            <div className="border-t pt-3" style={{ borderColor: "var(--border-hairline)" }}>
              <div className="mb-2 text-[11px] font-medium" style={{ color: "var(--text-secondary)" }}>
                Coverage
              </div>
              <dl className="space-y-1.5 text-[11px]">
                {[
                  { k: "Control TCP", v: String(status?.config.control_port ?? 59420) },
                  { k: "Media UDP", v: String(status?.config.media_udp_port ?? 59421) },
                  { k: "USB ADB TCP", v: String(status?.config.usb_media_tcp_port ?? 59422) },
                  { k: "Pairing PIN", v: status?.pairing.pin ?? "------" },
                  { k: "Connected peers", v: String(peers.length) },
                  { k: "Version", v: `v${APP_VERSION}` },
                ].map((row) => (
                  <div key={row.k} className="flex items-center justify-between gap-2">
                    <dt style={{ color: "var(--text-muted)" }}>{row.k}</dt>
                    <dd className="font-mono tabular-nums" style={{ color: "var(--text-primary)" }}>{row.v}</dd>
                  </div>
                ))}
              </dl>
            </div>
          </div>
        </aside>
      </div>

      {/* Pair QR / PIN Dialog */}
      <NativeDialog
        open={pairOpen}
        onClose={() => setPairOpen(false)}
        labelledBy="pair-dialog-title"
        maxWidth="400px"
      >
        <div className="p-5">
          <div className="mb-4 flex items-center justify-between">
            <h1 id="pair-dialog-title" className="flex items-center gap-2 text-[13px] font-semibold">
              <ShieldCheck className="h-4 w-4" style={{ color: "var(--emerald)" }} />
              Device Pairing
            </h1>
            <button type="button" onClick={() => setPairOpen(false)} className="icon-btn" aria-label="Close">
              <X className="h-4 w-4" />
            </button>
          </div>
          <div className="flex flex-col items-center gap-3.5 text-center">
            {status?.pairing.usb_tether_uri && (
              <div className="flex w-full gap-1.5">
                <button
                  type="button"
                  onClick={() => setQrMode("lan")}
                  className="flex-1 rounded-md border px-3 py-1.5 text-[11px] font-medium"
                  style={{
                    borderColor: qrMode === "lan" ? "var(--accent)" : "var(--border-strong)",
                    backgroundColor: qrMode === "lan" ? "var(--accent-soft)" : "var(--surface-1)",
                    color: qrMode === "lan" ? "var(--accent-text)" : "var(--text-secondary)",
                  }}
                >
                  LAN
                </button>
                <button
                  type="button"
                  onClick={() => setQrMode("usb_tether")}
                  className="flex-1 rounded-md border px-3 py-1.5 text-[11px] font-medium"
                  style={{
                    borderColor: qrMode === "usb_tether" ? "var(--accent)" : "var(--border-strong)",
                    backgroundColor: qrMode === "usb_tether" ? "var(--accent-soft)" : "var(--surface-1)",
                    color: qrMode === "usb_tether" ? "var(--accent-text)" : "var(--text-secondary)",
                  }}
                >
                  USB Tethering
                </button>
              </div>
            )}
            {qrSvg && <div className="rounded-lg bg-white p-2" dangerouslySetInnerHTML={{ __html: qrSvg }} />}
            <div className="font-mono text-2xl font-medium tracking-[0.28em]">{status?.pairing.pin}</div>
            <div className="font-mono text-[11px]" style={{ color: "var(--text-muted)" }}>
              {qrMode === "usb_tether" && status?.pairing.usb_tether_ip
                ? status.pairing.usb_tether_ip
                : status?.pairing.ip}
              :{status?.pairing.control_port}
            </div>
            <button
              type="button"
              onClick={async () => {
                const p = await regeneratePin();
                setStatus((prev) => (prev ? { ...prev, pairing: p } : prev));
                pushToast("PIN rotated", "info");
              }}
              className="btn-secondary"
            >
              <RefreshCw className="h-3.5 w-3.5" /> Rotate PIN
            </button>
          </div>
        </div>
      </NativeDialog>

      {/* Doctor Dialog */}
      <NativeDialog
        open={doctorOpen}
        onClose={() => setDoctorOpen(false)}
        labelledBy="doctor-dialog-title"
        maxWidth="480px"
      >
        <div className="p-5">
          <div className="mb-3 flex items-center justify-between">
            <h1 id="doctor-dialog-title" className="text-[13px] font-semibold">System Doctor</h1>
            <button type="button" onClick={() => setDoctorOpen(false)} className="icon-btn" aria-label="Close">
              <X className="h-4 w-4" />
            </button>
          </div>
          <div className="space-y-1.5">
            {doctor?.checks.map((c) => (
              <div key={c.name} className="well px-3 py-2 text-[11px]">
                <div className="flex items-center justify-between font-medium">
                  <span>{c.name}</span>
                  <span
                    className="font-mono text-[10px]"
                    style={{
                      color:
                        c.status === "ok"
                          ? "var(--emerald)"
                          : c.status === "warn"
                            ? "var(--signal)"
                            : "var(--rose)",
                    }}
                  >
                    {c.status.toUpperCase()}
                  </span>
                </div>
                <div className="mt-0.5" style={{ color: "var(--text-muted)" }}>{c.detail}</div>
                {c.hint && (
                  <div className="mt-1 font-mono text-[10px]" style={{ color: "var(--accent-text)" }}>
                    {c.hint}
                  </div>
                )}
              </div>
            ))}
            {doctor && doctor.firewall_commands.length > 0 && (
              <div className="well p-2.5">
                <div className="mb-1 flex items-center justify-between text-[10px] font-medium uppercase" style={{ color: "var(--text-muted)" }}>
                  <span>UFW rules</span>
                  <button type="button" onClick={() => copyText(doctor.firewall_commands.join("\n"), "UFW rules")} className="btn-ghost h-5 px-1.5 text-[10px]">
                    Copy
                  </button>
                </div>
                <pre className="overflow-x-auto font-mono text-[10px]" style={{ color: "var(--text-secondary)" }}>
                  {doctor.firewall_commands.join("\n")}
                </pre>
              </div>
            )}
          </div>
        </div>
      </NativeDialog>

      <ToastStack toasts={toasts} onDismiss={dismissToast} />
    </div>
  );
}

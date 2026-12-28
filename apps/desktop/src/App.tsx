import { listen } from "@tauri-apps/api/event";
import {
  Activity,
  AlertTriangle,
  CheckCircle2,
  Mic,
  Play,
  QrCode,
  RefreshCw,
  ShieldCheck,
  Smartphone,
  Square,
  Stethoscope,
  Usb,
  Volume2,
  VolumeX,
  Wifi,
  X,
} from "lucide-react";
import QRCode from "qrcode";
import { useEffect, useMemo, useRef, useState } from "react";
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

function dbToPercent(db: number): number {
  return Math.max(0, Math.min(100, ((db + 60) / 60) * 100));
}

function Sparkline({ values, color }: { values: number[]; color: string }) {
  const path = useMemo(() => {
    if (values.length < 2) return "";
    const max = Math.max(10, ...values);
    const w = 260;
    const h = 44;
    return values
      .map((v, i) => {
        const x = (i / (values.length - 1)) * w;
        const y = h - (v / max) * (h - 6) - 3;
        return `${i === 0 ? "M" : "L"}${x.toFixed(1)},${y.toFixed(1)}`;
      })
      .join(" ");
  }, [values]);

  return (
    <svg viewBox="0 0 260 44" className="h-11 w-full overflow-visible" aria-hidden="true">
      <path d={path} fill="none" stroke={color} strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round" />
    </svg>
  );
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
  const [jitterHistory, setJitterHistory] = useState<number[]>([0, 0, 0, 0, 0]);
  const [toast, setToast] = useState<string | null>(null);
  const [qrSvg, setQrSvg] = useState<string>("");
  const [doctor, setDoctor] = useState<DoctorReport | null>(null);
  const [showInputs, setShowInputs] = useState(false);
  const [qrMode, setQrMode] = useState<"lan" | "usb_tether">("lan");

  const pairDialogRef = useRef<HTMLDialogElement>(null);
  const doctorDialogRef = useRef<HTMLDialogElement>(null);

  const notify = (msg: string) => {
    setToast(msg);
    window.setTimeout(() => setToast((cur) => (cur === msg ? null : cur)), 3500);
  };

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
        setJitterHistory((prev) => [...prev.slice(-29), e.payload.jitter_ms]);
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
    QRCode.toString(uri, { type: "svg", margin: 1, width: 220 })
      .then(setQrSvg)
      .catch(() => setQrSvg(""));
  }, [qrMode, status?.pairing.uri, status?.pairing.usb_tether_uri]);

  const handleToggleServer = async () => {
    if (!status || !hasTauriRuntime()) return;
    try {
      const next = status.running ? await stopServer() : await startServer();
      setStatus(next);
      notify(next.running ? "SoundDrop server started" : "SoundDrop server stopped");
    } catch (e) {
      notify(`Server error: ${String(e)}`);
    }
  };

  const handleSelectDevice = async (deviceId: string) => {
    try {
      const next = await selectDevice(deviceId);
      setStatus(next);
      notify("Audio source updated");
    } catch (e) {
      notify(`Could not switch device: ${String(e)}`);
    }
  };

  const handleConfigChange = async (patch: Partial<EngineStatus["config"]>) => {
    if (!status) return;
    const nextCfg = { ...status.config, ...patch };
    try {
      const next = await updateStreamConfig(nextCfg);
      setStatus(next);
    } catch (e) {
      notify(`Config update failed: ${String(e)}`);
    }
  };

  const handleVirtualSpeaker = async () => {
    try {
      await toggleVirtualSpeaker();
      const [s, d] = await Promise.all([getStatus(), listAudioDevices()]);
      setStatus(s);
      setDevices(d);
      notify("Virtual Speaker enabled — select SoundDrop_Speaker as your OS output");
    } catch (e) {
      notify(`Virtual Speaker error: ${String(e)}`);
    }
  };

  const handleVirtualMic = async () => {
    try {
      await toggleVirtualMic();
      const s = await getStatus();
      setStatus(s);
      notify("SoundDrop Virtual Mic ready for Discord/OBS/Zoom");
    } catch (e) {
      notify(`Virtual Mic error: ${String(e)}`);
    }
  };

  const handleSetupUsb = async (serial?: string) => {
    try {
      const list = await setupAdbUsb(serial);
      const s = await getStatus();
      setStatus(s);
      notify(`USB ADB tunnel active for ${list.join(", ")}`);
    } catch (e) {
      notify(`USB ADB failed: ${String(e)}`);
    }
  };

  const openDoctor = async () => {
    try {
      const r = await runDoctor();
      setDoctor(r);
      doctorDialogRef.current?.showModal();
    } catch (e) {
      notify(`Doctor error: ${String(e)}`);
    }
  };

  const outputDevices = devices.filter((d) => d.kind === "output_monitor");
  const virtualDevices = devices.filter((d) => d.kind === "virtual_sink");
  const micDevices = devices.filter((d) => d.kind === "input_mic");
  const usbConnected = status?.adb_devices.some((d) => d.state === "device") ?? false;
  const usbTethers = status?.usb_tether_interfaces ?? [];

  return (
    <div className="min-h-screen p-5 md:p-7">
      <div className="mx-auto max-w-6xl space-y-5">
        {/* Header */}
        <header className="flex flex-wrap items-center justify-between gap-4">
          <div className="flex items-center gap-3">
            <div
              className="flex h-11 w-11 items-center justify-center rounded-2xl text-white shadow-lg"
              style={{ background: "linear-gradient(135deg, #0284c7, #6366f1)" }}
            >
              <Activity className="h-6 w-6" />
            </div>
            <div>
              <h1 className="text-xl font-bold tracking-tight">SoundDrop</h1>
              <p className="text-xs" style={{ color: "var(--muted)" }}>
                Low-Latency Encrypted Audio Bridge · SDP/1
              </p>
            </div>
          </div>

          <div className="flex flex-wrap items-center gap-2.5">
            <span
              className="inline-flex items-center gap-2 rounded-full border px-3 py-1.5 text-xs font-medium"
              style={{
                borderColor: "var(--border)",
                background: "var(--surface)",
                color: status?.running ? "var(--success)" : "var(--muted)",
              }}
            >
              <span
                className="h-2 w-2 rounded-full"
                style={{
                  background: status?.running ? "var(--success)" : "var(--muted)",
                }}
              />
              {status?.running
                ? `${status.peers.length > 0 ? "Streaming" : "Listening"} · ${status.pairing.ip}:${status.config.control_port}`
                : "Stopped"}
            </span>

            <button
              type="button"
              onClick={openDoctor}
              className="card inline-flex cursor-pointer items-center gap-1.5 rounded-xl px-3.5 py-2 text-xs font-medium transition hover:opacity-85"
            >
              <Stethoscope className="h-4 w-4" />
              Doctor
            </button>

            <button
              type="button"
              onClick={() => pairDialogRef.current?.showModal()}
              className="card inline-flex cursor-pointer items-center gap-1.5 rounded-xl px-3.5 py-2 text-xs font-medium transition hover:opacity-85"
            >
              <QrCode className="h-4 w-4" />
              Pair QR / PIN
            </button>

            <button
              type="button"
              onClick={handleToggleServer}
              className="inline-flex cursor-pointer items-center gap-2 rounded-xl px-4 py-2 text-xs font-semibold text-white transition hover:opacity-90"
              style={{
                background: status?.running ? "var(--danger)" : "var(--accent)",
              }}
            >
              {status?.running ? (
                <>
                  <Square className="h-3.5 w-3.5 fill-current" /> Stop
                </>
              ) : (
                <>
                  <Play className="h-3.5 w-3.5 fill-current" /> Start Server
                </>
              )}
            </button>
          </div>
        </header>

        {/* USB Tethering banner */}
        {usbTethers.map((ut) => (
          <div
            key={ut.interface}
            className="flex flex-wrap items-center justify-between gap-3 rounded-2xl border px-4 py-3"
            style={{
              borderColor: "color-mix(in srgb, var(--accent) 45%, transparent)",
              background: "color-mix(in srgb, var(--accent) 10%, var(--surface))",
            }}
          >
            <div className="flex items-center gap-3">
              <Usb className="h-5 w-5" style={{ color: "var(--accent)" }} />
              <div>
                <div className="text-sm font-semibold">
                  USB Tethering Active · {ut.interface} ({ut.ip})
                </div>
                <div className="text-xs" style={{ color: "var(--muted)" }}>
                  {ut.firewall_allowed
                    ? `Direct USB network ready (driver: ${ut.driver}) — zero Wi-Fi jitter.`
                    : `UFW needs a rule for ${ut.interface}: ${ut.firewall_command}`}
                </div>
              </div>
            </div>
            <div className="flex flex-wrap items-center gap-2">
              <button
                type="button"
                onClick={() => {
                  navigator.clipboard?.writeText(ut.ip).catch(() => {});
                  notify(`Copied USB IP ${ut.ip}`);
                }}
                className="card-muted cursor-pointer px-3 py-1.5 text-xs font-medium"
              >
                Copy IP
              </button>
              {!ut.firewall_allowed && ut.firewall_command && (
                <button
                  type="button"
                  onClick={() => {
                    navigator.clipboard?.writeText(ut.firewall_command!).catch(() => {});
                    notify("Copied UFW command");
                  }}
                  className="card-muted cursor-pointer px-3 py-1.5 text-xs font-medium"
                  style={{ color: "var(--warn)" }}
                >
                  Copy UFW Rule
                </button>
              )}
              <button
                type="button"
                onClick={() => {
                  setQrMode("usb_tether");
                  pairDialogRef.current?.showModal();
                }}
                className="cursor-pointer rounded-xl px-3.5 py-1.5 text-xs font-semibold text-white"
                style={{ background: "var(--accent)" }}
              >
                Show USB QR
              </button>
            </div>
          </div>
        ))}

        {/* USB ADB banner */}
        {usbConnected && (
          <div
            className="flex flex-wrap items-center justify-between gap-3 rounded-2xl border px-4 py-3"
            style={{
              borderColor: "color-mix(in srgb, var(--success) 45%, transparent)",
              background: "color-mix(in srgb, var(--success) 10%, var(--surface))",
            }}
          >
            <div className="flex items-center gap-3">
              <Usb className="h-5 w-5" style={{ color: "var(--success)" }} />
              <div>
                <div className="text-sm font-semibold">Android phone detected over USB</div>
                <div className="text-xs" style={{ color: "var(--muted)" }}>
                  Use one-click ADB reverse tunnel for sub-5ms audio with zero Wi-Fi jitter.
                </div>
              </div>
            </div>
            <button
              type="button"
              onClick={() => handleSetupUsb()}
              className="cursor-pointer rounded-xl px-4 py-2 text-xs font-semibold text-white"
              style={{ background: "var(--success)" }}
            >
              Enable USB Mode
            </button>
          </div>
        )}

        {/* Main Grid */}
        <main className="grid gap-5 lg:grid-cols-12">
          {/* Audio Source */}
          <section className="card p-5 lg:col-span-7">
            <div className="mb-4 flex items-center justify-between">
              <div>
                <h2 className="text-sm font-semibold">Audio Source</h2>
                <p className="text-xs" style={{ color: "var(--muted)" }}>
                  System outputs are separated from microphones to prevent feedback loops.
                </p>
              </div>
              <button
                type="button"
                onClick={handleVirtualSpeaker}
                className="card-muted cursor-pointer px-3 py-1.5 text-xs font-medium transition hover:opacity-85"
              >
                + Phone-Only Virtual Speaker
              </button>
            </div>

            <div className="space-y-4">
              <div>
                <div className="mb-2 text-[11px] font-semibold tracking-wider uppercase" style={{ color: "var(--success)" }}>
                  System Outputs (Recommended)
                </div>
                <div className="space-y-2">
                  {[...outputDevices, ...virtualDevices].map((d) => {
                    const selected = status?.config.device_id === d.id || (!status?.config.device_id && d.is_default);
                    return (
                      <button
                        key={d.id}
                        type="button"
                        onClick={() => handleSelectDevice(d.id)}
                        className="flex w-full cursor-pointer items-center justify-between rounded-xl border px-3.5 py-2.5 text-left transition"
                        style={{
                          borderColor: selected ? "var(--accent)" : "var(--border)",
                          background: selected
                            ? "color-mix(in srgb, var(--accent) 10%, var(--surface))"
                            : "var(--surface-alt)",
                        }}
                      >
                        <div className="min-w-0">
                          <div className="truncate text-sm font-medium">{d.name}</div>
                          <div className="truncate text-[11px]" style={{ color: "var(--muted)" }}>
                            {d.sample_rate} Hz · {d.channels}ch {d.is_default ? "· Default" : ""}
                          </div>
                        </div>
                        {selected && <CheckCircle2 className="h-4 w-4 shrink-0" style={{ color: "var(--accent)" }} />}
                      </button>
                    );
                  })}
                  {outputDevices.length === 0 && virtualDevices.length === 0 && (
                    <div className="card-muted p-3 text-xs" style={{ color: "var(--muted)" }}>
                      No output monitors found yet. Start in the Tauri desktop app or enable Virtual Speaker.
                    </div>
                  )}
                </div>
              </div>

              <div>
                <button
                  type="button"
                  onClick={() => setShowInputs((v) => !v)}
                  className="flex cursor-pointer items-center gap-1.5 text-xs font-medium"
                  style={{ color: "var(--warn)" }}
                >
                  <AlertTriangle className="h-3.5 w-3.5" />
                  {showInputs ? "Hide" : "Show"} Microphones / Inputs ({micDevices.length}) — Feedback Risk
                </button>
                {showInputs && (
                  <div className="mt-2 space-y-2">
                    {micDevices.map((d) => (
                      <button
                        key={d.id}
                        type="button"
                        onClick={() => handleSelectDevice(d.id)}
                        className="flex w-full cursor-pointer items-center justify-between rounded-xl border px-3.5 py-2 text-left text-xs"
                        style={{ borderColor: "var(--border)", background: "var(--surface-alt)" }}
                      >
                        <span className="truncate">{d.name}</span>
                        <span className="shrink-0" style={{ color: "var(--warn)" }}>
                          Feedback Risk
                        </span>
                      </button>
                    ))}
                  </div>
                )}
              </div>

              {/* Dual-channel VU meters */}
              <div className="card-muted space-y-2.5 p-3.5">
                <div className="flex items-center justify-between text-[11px] font-medium" style={{ color: "var(--muted)" }}>
                  <span>Live Output Level</span>
                  <span style={{ color: levels.clipping ? "var(--danger)" : "var(--muted)" }}>
                    {levels.clipping ? "CLIPPING" : `${levels.left_rms_db.toFixed(1)} / ${levels.right_rms_db.toFixed(1)} dBFS`}
                  </span>
                </div>
                {[
                  { label: "L", rms: levels.left_rms_db, peak: levels.left_peak_db },
                  { label: "R", rms: levels.right_rms_db, peak: levels.right_peak_db },
                ].map((ch) => (
                  <div key={ch.label} className="flex items-center gap-2">
                    <span className="w-4 text-[11px] font-semibold" style={{ color: "var(--muted)" }}>
                      {ch.label}
                    </span>
                    <div className="relative h-2.5 flex-1 overflow-hidden rounded-full bg-black/20">
                      <div
                        className="h-full rounded-full transition-[width] duration-75"
                        style={{
                          width: `${dbToPercent(ch.rms)}%`,
                          background: "linear-gradient(90deg, #10b981, #38bdf8, #f59e0b)",
                        }}
                      />
                      <div
                        className="absolute top-0 bottom-0 w-0.5 bg-white/90"
                        style={{ left: `${dbToPercent(ch.peak)}%` }}
                      />
                    </div>
                  </div>
                ))}
              </div>
            </div>
          </section>

          {/* Telemetry & Connected Devices */}
          <div className="space-y-5 lg:col-span-5">
            <section className="card p-5">
              <div className="mb-3 flex items-center justify-between">
                <h2 className="text-sm font-semibold">Live Telemetry</h2>
                <span className="text-[11px] font-medium" style={{ color: "var(--muted)" }}>
                  Jitter (ms)
                </span>
              </div>
              <Sparkline values={jitterHistory} color="#38bdf8" />
              <div className="mt-3 grid grid-cols-2 gap-2.5 sm:grid-cols-4">
                {[
                  { label: "RTT", value: `${telemetry.rtt_ms.toFixed(1)} ms` },
                  { label: "Jitter", value: `${telemetry.jitter_ms.toFixed(1)} ms` },
                  { label: "Loss", value: `${telemetry.packet_loss_pct.toFixed(1)}%` },
                  { label: "Bitrate", value: `${telemetry.bitrate_kbps.toFixed(0)} kbps` },
                ].map((m) => (
                  <div key={m.label} className="card-muted p-2.5">
                    <div className="text-[10px] uppercase tracking-wider" style={{ color: "var(--muted)" }}>
                      {m.label}
                    </div>
                    <div className="mt-0.5 text-sm font-semibold tabular-nums">{m.value}</div>
                  </div>
                ))}
              </div>
            </section>

            <section className="card p-5">
              <div className="mb-3 flex items-center justify-between">
                <h2 className="text-sm font-semibold">Connected Phones</h2>
                <div className="flex items-center gap-2">
                  <button
                    type="button"
                    onClick={() => status && setMute(!status.muted).then(() => setStatus({ ...status, muted: !status.muted }))}
                    className="card-muted cursor-pointer p-1.5"
                    aria-label={status?.muted ? "Unmute" : "Mute"}
                  >
                    {status?.muted ? (
                      <VolumeX className="h-4 w-4" style={{ color: "var(--danger)" }} />
                    ) : (
                      <Volume2 className="h-4 w-4" />
                    )}
                  </button>
                </div>
              </div>

              {status && (
                <label className="mb-4 flex items-center gap-3 text-xs">
                  <span style={{ color: "var(--muted)" }}>Master Gain</span>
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
                  <span className="w-10 text-right font-mono tabular-nums">
                    {Math.round(status.volume * 100)}%
                  </span>
                </label>
              )}

              {status && status.peers.length > 0 ? (
                <div className="space-y-2.5">
                  {status.peers.map((p) => (
                    <div key={p.session_id} className="card-muted flex items-center justify-between p-3">
                      <div className="flex items-center gap-2.5">
                        <Smartphone className="h-4 w-4" style={{ color: "var(--accent)" }} />
                        <div>
                          <div className="text-xs font-semibold">{p.device_name}</div>
                          <div className="text-[11px]" style={{ color: "var(--muted)" }}>
                            {p.addr} · {p.codec.toUpperCase()} {p.frame_ms}ms
                          </div>
                        </div>
                      </div>
                      <span
                        className="inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-[10px] font-semibold"
                        style={{
                          background: "color-mix(in srgb, var(--success) 16%, transparent)",
                          color: "var(--success)",
                        }}
                      >
                        {p.transport === "usb_tcp" ? <Usb className="h-3 w-3" /> : <Wifi className="h-3 w-3" />}
                        {p.transport === "usb_tcp" ? "USB ADB" : "LAN UDP"}
                      </span>
                    </div>
                  ))}
                </div>
              ) : (
                <div className="card-muted p-4 text-center text-xs" style={{ color: "var(--muted)" }}>
                  No phones connected yet. Open <strong>SoundDrop Android</strong> or tap{" "}
                  <strong>Pair QR / PIN</strong>.
                </div>
              )}
            </section>
          </div>

          {/* Engine Settings */}
          <section className="card p-5 lg:col-span-12">
            <div className="grid gap-5 md:grid-cols-4">
              <div>
                <div className="mb-2 text-xs font-semibold">Codec</div>
                <div className="flex gap-2">
                  {(["opus", "pcm16"] as Codec[]).map((c) => {
                    const active = status?.config.codec === c;
                    return (
                      <button
                        key={c}
                        type="button"
                        onClick={() => handleConfigChange({ codec: c })}
                        className="flex-1 cursor-pointer rounded-xl border px-3 py-2 text-xs font-medium"
                        style={{
                          borderColor: active ? "var(--accent)" : "var(--border)",
                          background: active
                            ? "color-mix(in srgb, var(--accent) 12%, var(--surface))"
                            : "var(--surface-alt)",
                        }}
                      >
                        {c === "opus" ? "Opus Low-Delay" : "PCM16 Lossless"}
                      </button>
                    );
                  })}
                </div>
              </div>

              <div>
                <div className="mb-2 text-xs font-semibold">Latency / Frame Size</div>
                <div className="flex gap-2">
                  {[5, 10, 20].map((ms) => {
                    const active = status?.config.frame_ms === ms;
                    return (
                      <button
                        key={ms}
                        type="button"
                        onClick={() => handleConfigChange({ frame_ms: ms })}
                        className="flex-1 cursor-pointer rounded-xl border px-2 py-2 text-xs font-medium"
                        style={{
                          borderColor: active ? "var(--accent)" : "var(--border)",
                          background: active
                            ? "color-mix(in srgb, var(--accent) 12%, var(--surface))"
                            : "var(--surface-alt)",
                        }}
                      >
                        {ms}ms
                      </button>
                    );
                  })}
                </div>
              </div>

              <div>
                <div className="mb-2 flex justify-between text-xs font-semibold">
                  <span>Opus Bitrate</span>
                  <span className="font-mono" style={{ color: "var(--muted)" }}>
                    {status?.config.bitrate_kbps ?? 192} kbps
                  </span>
                </div>
                <input
                  type="range"
                  min={64}
                  max={256}
                  step={32}
                  value={status?.config.bitrate_kbps ?? 192}
                  onChange={(e) => handleConfigChange({ bitrate_kbps: Number(e.target.value) })}
                  className="mt-2 w-full"
                />
              </div>

              <div>
                <div className="mb-2 text-xs font-semibold">Phone → PC Virtual Mic</div>
                <button
                  type="button"
                  onClick={handleVirtualMic}
                  className="flex w-full cursor-pointer items-center justify-center gap-2 rounded-xl border px-3 py-2 text-xs font-medium"
                  style={{
                    borderColor: status?.virtual_mic_active ? "var(--success)" : "var(--border)",
                    background: status?.virtual_mic_active
                      ? "color-mix(in srgb, var(--success) 12%, var(--surface))"
                      : "var(--surface-alt)",
                  }}
                >
                  <Mic className="h-4 w-4" />
                  {status?.virtual_mic_active ? "Virtual Mic Active" : "Enable Virtual Mic"}
                </button>
              </div>
            </div>
          </section>
        </main>

        {/* Native <dialog> — Pair QR / PIN */}
        <dialog ref={pairDialogRef} aria-labelledby="pair-dialog-title">
          <div className="p-6">
            <div className="mb-4 flex items-center justify-between">
              <h1 id="pair-dialog-title" className="flex items-center gap-2 text-lg font-bold">
                <ShieldCheck className="h-5 w-5" style={{ color: "var(--success)" }} />
                Encrypted Device Pairing
              </h1>
              <form method="dialog">
                <button type="submit" className="card-muted cursor-pointer p-1.5" aria-label="Close">
                  <X className="h-4 w-4" />
                </button>
              </form>
            </div>
            <div className="flex flex-col items-center gap-4 text-center">
              {status?.pairing.usb_tether_uri && (
                <div className="flex w-full gap-2">
                  <button
                    type="button"
                    onClick={() => setQrMode("lan")}
                    className="flex-1 cursor-pointer rounded-xl border px-3 py-1.5 text-xs font-medium"
                    style={{
                      borderColor: qrMode === "lan" ? "var(--accent)" : "var(--border)",
                      background:
                        qrMode === "lan"
                          ? "color-mix(in srgb, var(--accent) 12%, var(--surface))"
                          : "var(--surface-alt)",
                    }}
                  >
                    Wi-Fi LAN
                  </button>
                  <button
                    type="button"
                    onClick={() => setQrMode("usb_tether")}
                    className="flex-1 cursor-pointer rounded-xl border px-3 py-1.5 text-xs font-medium"
                    style={{
                      borderColor: qrMode === "usb_tether" ? "var(--accent)" : "var(--border)",
                      background:
                        qrMode === "usb_tether"
                          ? "color-mix(in srgb, var(--accent) 12%, var(--surface))"
                          : "var(--surface-alt)",
                    }}
                  >
                    USB Tethering
                  </button>
                </div>
              )}
              {qrSvg && (
                <div
                  className="rounded-2xl bg-white p-3 shadow-sm"
                  dangerouslySetInnerHTML={{ __html: qrSvg }}
                />
              )}
              <div>
                <div className="text-xs uppercase tracking-wider" style={{ color: "var(--muted)" }}>
                  6-Digit Pairing PIN
                </div>
                <div className="mt-1 font-mono text-3xl font-bold tracking-[0.28em]">
                  {status?.pairing.pin}
                </div>
                <div className="mt-1 text-xs" style={{ color: "var(--muted)" }}>
                  Host:{" "}
                  {qrMode === "usb_tether" && status?.pairing.usb_tether_ip
                    ? status.pairing.usb_tether_ip
                    : status?.pairing.ip}
                  :{status?.pairing.control_port} · X25519 + ChaCha20-Poly1305
                </div>
              </div>
              <button
                type="button"
                onClick={async () => {
                  const p = await regeneratePin();
                  setStatus((prev) => (prev ? { ...prev, pairing: p } : prev));
                }}
                className="card-muted inline-flex cursor-pointer items-center gap-2 px-4 py-2 text-xs font-medium"
              >
                <RefreshCw className="h-3.5 w-3.5" /> Rotate PIN
              </button>
            </div>
          </div>
        </dialog>

        {/* Native <dialog> — Diagnostics / Doctor */}
        <dialog ref={doctorDialogRef} aria-labelledby="doctor-dialog-title">
          <div className="p-6">
            <div className="mb-4 flex items-center justify-between">
              <h1 id="doctor-dialog-title" className="flex items-center gap-2 text-lg font-bold">
                <Stethoscope className="h-5 w-5" style={{ color: "var(--accent)" }} />
                System Doctor
              </h1>
              <form method="dialog">
                <button type="submit" className="card-muted cursor-pointer p-1.5" aria-label="Close">
                  <X className="h-4 w-4" />
                </button>
              </form>
            </div>
            <div className="space-y-2.5">
              {doctor?.checks.map((c) => (
                <div key={c.name} className="card-muted p-3">
                  <div className="flex items-center justify-between text-xs font-semibold">
                    <span>{c.name}</span>
                    <span
                      style={{
                        color:
                          c.status === "ok"
                            ? "var(--success)"
                            : c.status === "warn"
                              ? "var(--warn)"
                              : "var(--danger)",
                      }}
                    >
                      {c.status.toUpperCase()}
                    </span>
                  </div>
                  <p className="mt-1 text-xs" style={{ color: "var(--muted)" }}>
                    {c.detail}
                  </p>
                  {c.hint && (
                    <p className="mt-1 text-[11px]" style={{ color: "var(--accent)" }}>
                      {c.hint}
                    </p>
                  )}
                </div>
              ))}
              {doctor && doctor.firewall_commands.length > 0 && (
                <div className="card-muted p-3">
                  <div className="mb-1.5 text-xs font-semibold">Suggested UFW Commands</div>
                  <pre className="overflow-x-auto text-[11px] leading-relaxed">
                    {doctor.firewall_commands.join("\n")}
                  </pre>
                </div>
              )}
            </div>
          </div>
        </dialog>

        {toast && (
          <div
            className="fixed right-5 bottom-5 rounded-xl border px-4 py-2.5 text-xs font-medium shadow-xl"
            style={{ background: "var(--surface)", borderColor: "var(--accent)" }}
            role="status"
          >
            {toast}
          </div>
        )}
      </div>
    </div>
  );
}

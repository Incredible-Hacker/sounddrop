import { useEffect, useRef, useState } from "react";
import type { AudioLevels } from "../types";

type AnalyzerMode = "split" | "spectrum" | "waveform";

interface AudioAnalyzerProps {
  levels: AudioLevels;
  sampleRate?: number;
}

const BAND_COUNT = 32;
const FREQ_LABELS = ["60 Hz", "250 Hz", "1 kHz", "4 kHz", "16 kHz"];

function dbToNorm(db: number): number {
  return Math.max(0, Math.min(1, (db + 60) / 60));
}

export function AudioAnalyzer({ levels, sampleRate = 48000 }: AudioAnalyzerProps) {
  const [mode, setMode] = useState<AnalyzerMode>("split");
  const spectrumCanvasRef = useRef<HTMLCanvasElement | null>(null);
  const waveCanvasRef = useRef<HTMLCanvasElement | null>(null);
  const levelsRef = useRef<AudioLevels>(levels);
  const peaksRef = useRef<number[]>(Array(BAND_COUNT).fill(0));
  const smoothRef = useRef<number[]>(Array(BAND_COUNT).fill(0));
  const waveRef = useRef<number[]>(Array(64).fill(0));

  levelsRef.current = levels;

  useEffect(() => {
    let rafId = 0;

    const getVar = (name: string, fallback: string) => {
      const val = getComputedStyle(document.documentElement).getPropertyValue(name).trim();
      return val || fallback;
    };

    const draw = () => {
      const cur = levelsRef.current;
      const spectrum = cur.spectrum && cur.spectrum.length === BAND_COUNT ? cur.spectrum : null;
      const waveform = cur.waveform && cur.waveform.length > 0 ? cur.waveform : null;

      const textMuted = getVar("--text-muted", "#96968e");
      const borderLine = getVar("--border-hairline", "#222220");
      const accent = getVar("--accent", "#9aa6f5");
      const emerald = getVar("--emerald", "#79c99e");
      const signal = getVar("--signal", "#e8b45c");
      const rose = getVar("--rose", "#ee8c8c");
      const surface = getVar("--bg-canvas", "#111110");

      // Update smoothed spectrum & peak caps
      for (let i = 0; i < BAND_COUNT; i++) {
        const target = spectrum ? spectrum[i] : 0;
        const prev = smoothRef.current[i];
        smoothRef.current[i] = target > prev ? prev + (target - prev) * 0.55 : prev * 0.86 + target * 0.14;
        peaksRef.current[i] = Math.max(smoothRef.current[i], peaksRef.current[i] - 0.009);
      }

      if (waveform) {
        if (waveRef.current.length !== waveform.length) {
          waveRef.current = [...waveform];
        } else {
          for (let i = 0; i < waveform.length; i++) {
            waveRef.current[i] = waveRef.current[i] * 0.35 + waveform[i] * 0.65;
          }
        }
      }

      // Draw Spectrum Canvas
      const sCanvas = spectrumCanvasRef.current;
      if (sCanvas) {
        const dpr = window.devicePixelRatio || 1;
        const rect = sCanvas.getBoundingClientRect();
        const w = Math.max(100, Math.floor(rect.width));
        const h = Math.max(80, Math.floor(rect.height));
        if (sCanvas.width !== w * dpr || sCanvas.height !== h * dpr) {
          sCanvas.width = w * dpr;
          sCanvas.height = h * dpr;
        }
        const ctx = sCanvas.getContext("2d");
        if (ctx) {
          ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
          ctx.clearRect(0, 0, w, h);

          const padL = 32;
          const padR = 8;
          const padT = 10;
          const padB = 20;
          const plotW = w - padL - padR;
          const plotH = h - padT - padB;

          // dB horizontal grid lines
          ctx.strokeStyle = borderLine;
          ctx.lineWidth = 1;
          ctx.fillStyle = textMuted;
          ctx.font = '10px "Inter", system-ui, sans-serif';
          ctx.textAlign = "right";
          ctx.textBaseline = "middle";

          const dbs = [0, -12, -24, -48];
          for (const db of dbs) {
            const y = padT + (1 - dbToNorm(db)) * plotH;
            ctx.beginPath();
            ctx.moveTo(padL, Math.round(y) + 0.5);
            ctx.lineTo(w - padR, Math.round(y) + 0.5);
            ctx.stroke();
            ctx.fillText(`${db}`, padL - 6, y);
          }

          // Bars + peak hold caps
          const gap = 3;
          const barW = Math.max(2, (plotW - gap * (BAND_COUNT - 1)) / BAND_COUNT);

          for (let i = 0; i < BAND_COUNT; i++) {
            const val = smoothRef.current[i];
            const peak = peaksRef.current[i];
            const x = padL + i * (barW + gap);
            const barH = Math.max(2, val * plotH);
            const y = padT + plotH - barH;

            // Quiet bar base track
            ctx.fillStyle = borderLine;
            ctx.globalAlpha = 0.35;
            ctx.fillRect(x, padT, barW, plotH);

            // Live magnitude bar (studio emerald/indigo/amber/rose thresholds)
            ctx.globalAlpha = 0.92;
            const grad = ctx.createLinearGradient(0, padT + plotH, 0, padT);
            grad.addColorStop(0, emerald);
            grad.addColorStop(0.62, accent);
            grad.addColorStop(0.86, signal);
            grad.addColorStop(1, rose);
            ctx.fillStyle = grad;
            ctx.beginPath();
            ctx.roundRect(x, y, barW, barH, [2, 2, 0, 0]);
            ctx.fill();

            // Peak hold cap
            if (peak > 0.02) {
              const py = padT + plotH - peak * plotH;
              ctx.fillStyle = peak > 0.88 ? rose : signal;
              ctx.fillRect(x, Math.max(padT, py - 1.5), barW, 2);
            }
          }
          ctx.globalAlpha = 1;

          // Frequency axis labels
          ctx.fillStyle = textMuted;
          ctx.textAlign = "center";
          ctx.textBaseline = "top";
          FREQ_LABELS.forEach((lbl, idx) => {
            const x = padL + (idx / (FREQ_LABELS.length - 1)) * plotW;
            ctx.fillText(lbl, x, h - 14);
          });
        }
      }

      // Draw Oscilloscope Waveform Canvas
      const wCanvas = waveCanvasRef.current;
      if (wCanvas) {
        const dpr = window.devicePixelRatio || 1;
        const rect = wCanvas.getBoundingClientRect();
        const w = Math.max(100, Math.floor(rect.width));
        const h = Math.max(80, Math.floor(rect.height));
        if (wCanvas.width !== w * dpr || wCanvas.height !== h * dpr) {
          wCanvas.width = w * dpr;
          wCanvas.height = h * dpr;
        }
        const ctx = wCanvas.getContext("2d");
        if (ctx) {
          ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
          ctx.fillStyle = surface;
          ctx.clearRect(0, 0, w, h);

          const padT = 10;
          const padB = 20;
          const plotH = h - padT - padB;
          const midY = padT + plotH / 2;

          // Reference lines (+0.5, 0, -0.5)
          ctx.strokeStyle = borderLine;
          ctx.lineWidth = 1;
          for (const frac of [0.25, 0.5, 0.75]) {
            const y = Math.round(padT + frac * plotH) + 0.5;
            ctx.beginPath();
            ctx.moveTo(0, y);
            ctx.lineTo(w, y);
            ctx.stroke();
          }

          // Waveform curve
          const pts = waveRef.current;
          ctx.beginPath();
          for (let i = 0; i < pts.length; i++) {
            const x = (i / Math.max(1, pts.length - 1)) * w;
            const amp = Math.max(-1, Math.min(1, pts[i] * 1.35));
            const y = midY - amp * (plotH * 0.46);
            if (i === 0) ctx.moveTo(x, y);
            else ctx.lineTo(x, y);
          }
          ctx.strokeStyle = cur.clipping ? rose : accent;
          ctx.lineWidth = 1.75;
          ctx.lineJoin = "round";
          ctx.lineCap = "round";
          ctx.stroke();

          // Soft fill to center axis
          ctx.lineTo(w, midY);
          ctx.lineTo(0, midY);
          ctx.closePath();
          ctx.fillStyle = cur.clipping ? rose : accent;
          ctx.globalAlpha = 0.12;
          ctx.fill();
          ctx.globalAlpha = 1;

          // Bottom caption
          ctx.fillStyle = textMuted;
          ctx.font = '10px "Inter", system-ui, sans-serif';
          ctx.textAlign = "left";
          ctx.textBaseline = "top";
          ctx.fillText("Stereo sum waveform", 2, h - 14);
          ctx.textAlign = "right";
          ctx.fillText(`${(sampleRate / 1000).toFixed(0)} kHz · 256-pt FFT`, w - 2, h - 14);
        }
      }

      rafId = window.requestAnimationFrame(draw);
    };

    rafId = window.requestAnimationFrame(draw);
    return () => window.cancelAnimationFrame(rafId);
  }, [sampleRate]);

  return (
    <div className="flex flex-col gap-3">
      {/* Header + View Switcher */}
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-center gap-3 text-[11px] tabular-nums">
          <span className="font-semibold" style={{ color: "var(--text-primary)" }}>
            Real-time Audio Analyzer
          </span>
          <span style={{ color: levels.clipping ? "var(--rose)" : "var(--text-muted)" }}>
            {levels.clipping
              ? "Clipping detected"
              : `L ${levels.left_rms_db.toFixed(1)} dB · R ${levels.right_rms_db.toFixed(1)} dB`}
          </span>
        </div>

        <div className="flex items-center gap-1 rounded-md border p-0.5" style={{ borderColor: "var(--border-hairline)", backgroundColor: "var(--surface-1)" }}>
          {(
            [
              { id: "split", label: "Split" },
              { id: "spectrum", label: "Spectrum" },
              { id: "waveform", label: "Waveform" },
            ] as const
          ).map((item) => {
            const active = mode === item.id;
            return (
              <button
                key={item.id}
                type="button"
                onClick={() => setMode(item.id)}
                className="rounded px-2 py-0.5 text-[11px] font-medium transition-colors"
                style={{
                  backgroundColor: active ? "var(--accent-soft)" : "transparent",
                  color: active ? "var(--accent-text)" : "var(--text-muted)",
                }}
              >
                {item.label}
              </button>
            );
          })}
        </div>
      </div>

      {/* Canvases */}
      <div className={`grid gap-3 ${mode === "split" ? "md:grid-cols-12" : "grid-cols-1"}`}>
        {(mode === "split" || mode === "spectrum") && (
          <div
            className={`rounded-lg border p-2.5 ${mode === "split" ? "md:col-span-7" : ""}`}
            style={{ backgroundColor: "var(--bg-canvas)", borderColor: "var(--border-hairline)" }}
          >
            <canvas ref={spectrumCanvasRef} className="block h-[148px] w-full" aria-label="32-band audio frequency spectrum analyzer" />
          </div>
        )}

        {(mode === "split" || mode === "waveform") && (
          <div
            className={`rounded-lg border p-2.5 ${mode === "split" ? "md:col-span-5" : ""}`}
            style={{ backgroundColor: "var(--bg-canvas)", borderColor: "var(--border-hairline)" }}
          >
            <canvas ref={waveCanvasRef} className="block h-[148px] w-full" aria-label="Live audio waveform oscilloscope" />
          </div>
        )}
      </div>

      {/* Compact Stereo Peak Meters */}
      <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
        {[
          { label: "Left", rms: levels.left_rms_db, peak: levels.left_peak_db },
          { label: "Right", rms: levels.right_rms_db, peak: levels.right_peak_db },
        ].map((ch) => (
          <div key={ch.label} className="flex items-center gap-2.5 text-[11px] tabular-nums">
            <span className="w-9" style={{ color: "var(--text-muted)" }}>
              {ch.label}
            </span>
            <div className="relative h-2 flex-1 overflow-hidden rounded-full" style={{ backgroundColor: "var(--surface-3)" }}>
              <div
                className="h-full rounded-full transition-[width] duration-75"
                style={{
                  width: `${dbToNorm(ch.rms) * 100}%`,
                  backgroundColor: levels.clipping ? "var(--rose)" : "var(--emerald)",
                }}
              />
              <div
                className="absolute top-0 bottom-0 w-0.5"
                style={{
                  left: `${dbToNorm(ch.peak) * 100}%`,
                  backgroundColor: "var(--signal)",
                }}
              />
            </div>
            <span className="w-12 text-right" style={{ color: "var(--text-secondary)" }}>
              {ch.peak.toFixed(1)} dB
            </span>
          </div>
        ))}
      </div>
    </div>
  );
}

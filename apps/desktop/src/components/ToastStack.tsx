import { X } from "lucide-react";

export type ToastTone = "info" | "success" | "warning" | "error";

export interface ToastItem {
  id: number;
  tone: ToastTone;
  message: string;
}

interface ToastStackProps {
  toasts: ToastItem[];
  onDismiss: (id: number) => void;
}

function toneColor(tone: ToastTone): string {
  switch (tone) {
    case "success":
      return "var(--emerald)";
    case "warning":
      return "var(--amber)";
    case "error":
      return "var(--rose)";
    default:
      return "var(--accent)";
  }
}

export function ToastStack({ toasts, onDismiss }: ToastStackProps) {
  if (toasts.length === 0) return null;

  return (
    <div
      role="status"
      aria-live="polite"
      className="pointer-events-none fixed right-4 bottom-9 z-50 flex w-80 max-w-[calc(100vw-32px)] flex-col gap-2"
    >
      {toasts.map((toast) => (
        <div
          key={toast.id}
          className="pointer-events-auto flex items-start justify-between gap-2.5 rounded-md border px-3 py-2.5 text-xs"
          style={{
            backgroundColor: "var(--bg-surface)",
            borderColor: "var(--border-strong)",
            borderLeftWidth: "3px",
            borderLeftColor: toneColor(toast.tone),
            boxShadow: "var(--shadow-popover)",
            color: "var(--text-primary)",
          }}
        >
          <p className="leading-snug">{toast.message}</p>
          <button
            type="button"
            onClick={() => onDismiss(toast.id)}
            aria-label="Dismiss notification"
            className="flex h-4 w-4 shrink-0 items-center justify-center rounded hover:bg-[var(--bg-hover)]"
            style={{ color: "var(--text-muted)" }}
          >
            <X className="h-3 w-3" />
          </button>
        </div>
      ))}
    </div>
  );
}

import type { Metadata, Viewport } from "next";
import Link from "next/link";
import { Github } from "lucide-react";
import "./globals.css";

export const metadata: Metadata = {
  title: "SoundDrop — Ultra-Low-Latency PC ↔ Android Audio",
  description:
    "Open-source, end-to-end encrypted audio streaming over UDP+Opus, USB Tethering, and USB ADB. Built with Rust, Tauri v2, Kotlin/Compose, and NDK AAudio.",
};

export const viewport: Viewport = {
  colorScheme: "light dark",
};

export default function RootLayout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="en">
      <head>
        <meta name="color-scheme" content="light dark" />
      </head>
      <body className="flex min-h-screen flex-col">
        <a
          href="#main-content"
          className="sr-only focus:not-sr-only focus:fixed focus:top-3 focus:left-3 focus:z-50 focus:rounded-md focus:px-3 focus:py-2 focus:text-xs focus:font-semibold"
          style={{ background: "var(--accent-fill)", color: "#fff" }}
        >
          Skip to main content
        </a>

        <header
          className="sticky top-0 z-40 border-b backdrop-blur-md"
          style={{
            borderColor: "var(--border)",
            background: "color-mix(in srgb, var(--surface) 88%, transparent)",
          }}
        >
          <div className="mx-auto flex h-12 max-w-5xl items-center justify-between px-5">
            <Link href="/" className="flex items-center gap-2.5 text-[13px] font-semibold tracking-tight">
              <svg width="22" height="22" viewBox="0 0 24 24" fill="none" aria-hidden="true">
                <rect width="24" height="24" rx="6" fill="var(--accent-fill)" />
                <rect x="6" y="10" width="2.4" height="4" rx="1.2" fill="#fff" />
                <rect x="10.8" y="6.5" width="2.4" height="11" rx="1.2" fill="#fff" />
                <rect x="15.6" y="8.5" width="2.4" height="7" rx="1.2" fill="#fff" />
              </svg>
              <span>SoundDrop</span>
            </Link>

            <nav aria-label="Primary" className="flex items-center gap-5 text-[13px] font-medium">
              <Link href="/download" className="transition hover:opacity-75" style={{ color: "var(--text-secondary)" }}>
                Download
              </Link>
              <Link href="/docs" className="transition hover:opacity-75" style={{ color: "var(--text-secondary)" }}>
                Docs
              </Link>
              <Link href="/security" className="transition hover:opacity-75" style={{ color: "var(--text-secondary)" }}>
                Security
              </Link>
              <a
                href="https://github.com/Incredible-Hacker/sounddrop"
                target="_blank"
                rel="noreferrer"
                className="inline-flex h-7 items-center gap-1.5 rounded-md border px-2.5 text-xs font-medium transition hover:opacity-85"
                style={{ borderColor: "var(--border-strong)", background: "var(--surface-raised)" }}
              >
                <Github className="h-3.5 w-3.5" />
                GitHub
              </a>
            </nav>
          </div>
        </header>

        <main id="main-content" className="flex-1">
          {children}
        </main>

        <footer className="mt-16 border-t py-8" style={{ borderColor: "var(--border)" }}>
          <div className="mx-auto flex max-w-5xl flex-wrap items-center justify-between gap-4 px-5 text-xs" style={{ color: "var(--muted)" }}>
            <p className="font-mono">SoundDrop v0.2.1 · MIT License · Zero Cloud</p>
            <div className="flex gap-5">
              <Link href="/docs" className="hover:underline">Protocol Spec</Link>
              <Link href="/security" className="hover:underline">Security Model</Link>
              <a
                href="https://github.com/Incredible-Hacker/sounddrop"
                target="_blank"
                rel="noreferrer"
                className="hover:underline"
              >
                Source Code
              </a>
            </div>
          </div>
        </footer>
      </body>
    </html>
  );
}

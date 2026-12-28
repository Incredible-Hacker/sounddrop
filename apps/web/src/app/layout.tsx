import type { Metadata, Viewport } from "next";
import Link from "next/link";
import { Activity, Github } from "lucide-react";
import "./globals.css";

export const metadata: Metadata = {
  title: "SoundDrop — Ultra-Low-Latency PC ↔ Android Audio",
  description:
    "Open-source, end-to-end encrypted audio streaming over UDP+Opus and one-click USB ADB. Built with Rust, Tauri v2, Kotlin/Jetpack Compose, and NDK AAudio.",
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
      <body className="min-h-screen flex flex-col">
        <a
          href="#main-content"
          className="sr-only focus:not-sr-only focus:fixed focus:top-3 focus:left-3 focus:z-50 focus:rounded-lg focus:px-3 focus:py-2 focus:text-sm focus:font-semibold"
          style={{ background: "var(--accent)", color: "#fff" }}
        >
          Skip to main content
        </a>

        <header
          className="sticky top-0 z-40 border-b backdrop-blur-md"
          style={{
            borderColor: "var(--border)",
            background: "color-mix(in srgb, var(--bg) 82%, transparent)",
          }}
        >
          <div className="mx-auto flex h-16 max-w-6xl items-center justify-between px-5">
            <Link href="/" className="flex items-center gap-2.5 font-bold tracking-tight">
              <span
                className="flex h-8 w-8 items-center justify-center rounded-xl text-white"
                style={{ background: "linear-gradient(135deg, #0284c7, #6366f1)" }}
              >
                <Activity className="h-4 w-4" />
              </span>
              <span>SoundDrop</span>
            </Link>

            <nav aria-label="Primary" className="flex items-center gap-5 text-sm font-medium">
              <Link href="/download" className="transition hover:opacity-75">
                Download
              </Link>
              <Link href="/docs" className="transition hover:opacity-75">
                Docs
              </Link>
              <Link href="/security" className="transition hover:opacity-75">
                Security
              </Link>
              <a
                href="https://github.com/Incredible-Hacker/sounddrop"
                target="_blank"
                rel="noreferrer"
                className="inline-flex items-center gap-1.5 rounded-full border px-3.5 py-1.5 text-xs font-semibold transition hover:opacity-85"
                style={{ borderColor: "var(--border)", background: "var(--surface)" }}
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

        <footer className="mt-20 border-t py-10" style={{ borderColor: "var(--border)" }}>
          <div className="mx-auto flex max-w-6xl flex-wrap items-center justify-between gap-4 px-5 text-xs" style={{ color: "var(--muted)" }}>
            <p>SoundDrop · MIT License · Zero Cloud, Zero Telemetry</p>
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

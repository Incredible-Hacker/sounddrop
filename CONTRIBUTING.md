# Contributing to SoundDrop

Thank you for contributing to SoundDrop! We welcome bug reports, documentation improvements, audio backend adapters, Android UX polish, and protocol enhancements.

## Development Workflow

1. Fork the repository and create a feature branch from `main`.
2. Ensure all required toolchains are installed (Rust stable, Node.js + `pnpm`, Android SDK/NDK + JDK 17 if touching `apps/android`).
3. Make focused, well-tested changes.
4. Before submitting a PR, verify:
   ```bash
   cargo fmt --all -- --check
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   pnpm --filter @sounddrop/desktop build
   pnpm --filter @sounddrop/web build
   ```
5. Open a Pull Request describing the motivation, changes, and verification performed.

## Code Conventions

- **Rust:** Follow `rustfmt` defaults and keep `clippy -D warnings` clean. Prefer explicit error types (`thiserror`) in library crates and `anyhow` in binaries.
- **TypeScript / React / Next.js:** Strict TypeScript, semantic HTML, support both light and dark color schemes via `color-scheme` and `light-dark()`.
- **Kotlin / Android:** Follow official Kotlin formatting, keep audio callbacks lock-free and allocation-free inside C++ AAudio.
- **Security:** Never log pairing PINs, private keys, or session keys in production logs. Any change to `sounddrop-protocol` must include round-trip and tamper-rejection unit tests.

## Commit Style

Use [Conventional Commits](https://www.conventionalcommits.org/):

- `feat(audio): add adaptive jitter buffer reset on underrun burst`
- `fix(android): release WifiLock on service destroy`
- `docs(protocol): clarify nonce construction for bidirectional streams`

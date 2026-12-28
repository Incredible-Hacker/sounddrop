# Deployment & Release Guide

## 1. Website Deployment

### GitHub Pages (Automatic)
The workflow `.github/workflows/deploy-web.yml` builds `apps/web` with:
```bash
STATIC_EXPORT=true NEXT_PUBLIC_BASE_PATH=/sounddrop pnpm --filter @sounddrop/web build
```
and deploys `apps/web/out` to `https://incredible-hacker.github.io/sounddrop/` on every push to `main`.

### Vercel (Optional Custom Domain)
Connect the GitHub repository in Vercel — `vercel.json` is preconfigured at the repository root.

## 2. Tagged Releases (Desktop + CLI + Android)

Push a semantic version tag to trigger `.github/workflows/release.yml`:

```bash
git tag v0.1.0
git push origin v0.1.0
```

The release matrix builds:
- Linux: Desktop `.AppImage` / `.deb` + `sounddrop-cli` tar.gz
- Windows: Desktop `.msi` / `.exe` + `sounddrop-cli` zip
- macOS: Desktop `.dmg` + `sounddrop-cli` tar.gz
- Android: APK (unsigned unless signing secrets are configured)
- `SHA256SUMS.txt` checksum manifest

### Optional Android Release Signing Secrets
Configure these GitHub repository secrets to produce signed release APKs:
- `ANDROID_KEYSTORE_BASE64`
- `ANDROID_KEYSTORE_PASSWORD`
- `ANDROID_KEY_ALIAS`
- `ANDROID_KEY_PASSWORD`

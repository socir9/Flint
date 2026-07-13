# Building OrbitChat

## Contracts and server image

```powershell
Set-Location "I:\orbi chat\client"
npm ci --no-audit --no-fund
npm run contracts:generate
npm run contracts:check
Set-Location "I:\orbi chat"
docker build --pull --no-cache -f server/Dockerfile -t orbitchat-api:0.1.0-rc.0 server
```

Run generation twice; the second run and `contracts:check` must leave no Git diff.

## Windows NSIS

```powershell
Set-Location "I:\orbi chat\client"
npm run icons
npm run build
npx electron-builder --win nsis --x64 --publish never
```

Output: `I:\orbi chat\dist\windows\OrbitChat-Setup-0.1.0-rc.0.exe`. Signing is not configured.

## Linux deb

Run on Ubuntu/WSL/Docker with the locked `package-lock.json`:

```bash
cd /path/to/orbi\ chat/client
npm ci --no-audit --no-fund
npm run icons
npm run build
npx electron-builder --linux deb --x64 --publish never
```

Output: `dist/linux/orbitchat_0.1.0-rc.0_amd64.deb` relative to the repository root. Do not rename an
archive to `.deb`; verify with `dpkg-deb -f` and `dpkg-deb -c`. Publishing and image pushes are not
part of these commands.

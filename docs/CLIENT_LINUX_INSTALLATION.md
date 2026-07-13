# Linux client installation

Artifact: `I:\orbi chat\dist\linux\orbitchat_0.1.0-rc.0_amd64.deb`.

```bash
sha256sum orbitchat_0.1.0-rc.0_amd64.deb
sudo apt install ./orbitchat_0.1.0-rc.0_amd64.deb
/usr/bin/orbitchat
sudo apt remove orbitchat-client
```

The package declares amd64 and Ubuntu 24.04's `libasound2t64` plus the required GTK/NSS/secret/X11
runtime libraries. It installs `/usr/bin/orbitchat`, `/opt/OrbitChat`, a validated desktop entry,
and hicolor icons. The bundled `chrome-sandbox` is root-owned mode 4755.

Install/uninstall/reinstall and a headless Xvfb launch passed in a fresh Ubuntu 24.04 container only
with Chromium `--no-sandbox`, because Docker Desktop denied the nested PID/network namespace used
by Chromium. Package sandbox permissions were inspected and correct, but a normal sandboxed launch
on an Ubuntu VM remains required. Linux system-audio sharing is unsupported and must show a
video-only fallback.

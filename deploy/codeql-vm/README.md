# Flint CodeQL self-hosted runner deployment

One install command on `technolutions`:

```bash
sudo ./install.sh
```

Rollback:

```bash
sudo ./rollback.sh
```

## What it builds

- `codeql-vm` and `codeql-egress` network namespaces. Forwarding is disabled in the egress namespace, so the VM can only reach the Squid proxy and DNS there; losing nftables does not open a path to the host.
- Squid with a domain allowlist and a private-address deny rule, plus dnsmasq.
- `codeql-vm.service` running QEMU as the unprivileged `codeqlvm` user with `CPUQuota=1600%`, `MemoryMax=44G`, swap disabled and `nice 19`.
- `prepare.sh` before every boot: GitHub App JWT -> installation token -> JIT runner config -> fresh seed ISO -> fresh disk overlay.
- Inside the VM an ephemeral runner executes exactly one job; `ExecStopPost` powers the VM off and the service repeats the cycle. No runner credentials are stored in the base image.

## Prerequisites

- GitHub App `flint-codeql-runner` (App ID 6251607, installation 193713438) installed on `socir9/Flint`.
- Key at `~/.config/flint-codeql/app.pem` (the installer copies it to `/etc/flint-codeql/app.pem`).

## After install

Isolation pre-checks run during install. Then:

```bash
sudo systemctl start codeql-vm.service
```

The runner appears in `socir9/Flint` Settings -> Actions -> Runners as an ephemeral JIT runner.

#!/usr/bin/env bash
# Runs as root from codeql-vm.service (ExecStartPre=+). Creates a fresh JIT
# runner configuration and resets the VM disk overlay before every boot.
set -euo pipefail
BASE=/var/lib/codeql-vm
RUN=$BASE/run
IMG=$BASE/base/base.img
KEY=/etc/flint-codeql/app.pem
APP_ID=6251607
INSTALLATION_ID=193713438
REPO=socir9/Flint

# This script runs as ExecStartPre inside the VM network namespace. GitHub is
# reachable only through the egress proxy, so use it explicitly.
export HTTP_PROXY=http://10.200.0.1:3128
export HTTPS_PROXY=http://10.200.0.1:3128
export NO_PROXY=

[ -d "$RUN" ] && [ ! -L "$RUN" ] || { echo "Unsafe run directory"; exit 1; }

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

now=$(date +%s); iat=$((now - 60)); exp=$((iat + 540))
b64() { basenc --base64url | tr -d '=\n'; }
header=$(printf '{"alg":"RS256","typ":"JWT"}' | b64)
payload=$(printf '{"iat":%d,"exp":%d,"iss":"%s"}' "$iat" "$exp" "$APP_ID" | b64)
sig=$(printf '%s.%s' "$header" "$payload" | openssl dgst -sha256 -sign "$KEY" | b64)
jwt="$header.$payload.$sig"

token=$(curl -fsS -X POST -H "Authorization: Bearer $jwt" -H 'Accept: application/vnd.github+json' \
    "https://api.github.com/app/installations/$INSTALLATION_ID/access_tokens" \
    | python3 -c 'import json,sys; print(json.load(sys.stdin)["token"])')

jit=$(curl -fsS -X POST -H "Authorization: Bearer $token" -H 'Accept: application/vnd.github+json' \
    "https://api.github.com/repos/$REPO/actions/runners/generate-jitconfig" \
    -d "{\"name\":\"technolutions-codeql-rust-$(date +%s)\",\"runner_group_id\":1,\"labels\":[\"codeql-rust\",\"technolutions\"],\"work_folder\":\"_work\"}" \
    | python3 -c 'import json,sys; print(json.load(sys.stdin)["encoded_jit_config"])')

cat > "$tmp/user-data" <<'CLOUD'
#cloud-config
hostname: codeql-runner
http_proxy: http://10.200.0.1:3128
https_proxy: http://10.200.0.1:3128
apt:
  http_proxy: http://10.200.0.1:3128
  https_proxy: http://10.200.0.1:3128
packages: [libicu74]
users:
  - name: runner
    shell: /bin/bash
    lock_passwd: true
write_files:
  - path: /etc/profile.d/95-codeql-proxy.sh
    permissions: '0644'
    content: |
      export HTTP_PROXY=http://10.200.0.1:3128
      export HTTPS_PROXY=http://10.200.0.1:3128
      export ALL_PROXY=http://10.200.0.1:3128
      export NO_PROXY=localhost,127.0.0.1
  - path: /etc/codeql/jit-config
    permissions: '0640'
    owner: root:runner
    content: "__JIT__"
  - path: /usr/local/bin/run-jit
    permissions: '0755'
    content: |
      #!/bin/bash
      exec /opt/actions-runner/run.sh --jitconfig "$(cat /etc/codeql/jit-config)"
  - path: /etc/systemd/system/codeql-jit-runner.service
    content: |
      [Unit]
      After=network-online.target
      [Service]
      User=runner
      Environment=PATH=/home/runner/.cargo/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin
      Environment=HTTP_PROXY=http://10.200.0.1:3128
      Environment=HTTPS_PROXY=http://10.200.0.1:3128
      Environment=ALL_PROXY=http://10.200.0.1:3128
      Environment=NO_PROXY=localhost,127.0.0.1
      ExecStart=/usr/local/bin/run-jit
      ExecStopPost=+/sbin/poweroff
      [Install]
      WantedBy=multi-user.target
runcmd:
  - mkdir -p /mnt /opt/actions-runner /etc/codeql
  - mount -t 9p -o trans=virtio,version=9p2000.L,ro runner-tools /mnt
  - cp -a /mnt/. /opt/actions-runner/
  - chown -R runner:runner /opt/actions-runner
  - runuser -u runner -- bash -c 'curl --proto "=https" --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain 1.98.0'
  - systemctl daemon-reload
  - systemctl enable --now codeql-jit-runner.service
CLOUD
sed -i "s|__JIT__|$jit|" "$tmp/user-data"
printf 'instance-id: codeql-%s\nlocal-hostname: codeql-runner\n' "$(date +%s)" > "$tmp/meta-data"

cloud-localds "$tmp/seed.iso" "$tmp/user-data" "$tmp/meta-data"
qemu-img create -f qcow2 -F qcow2 -b "$IMG" "$tmp/disk.qcow2" 120G >/dev/null
rm -f "$RUN/seed.iso" "$RUN/disk.qcow2"
mv -T "$tmp/seed.iso" "$RUN/seed.iso"
mv -T "$tmp/disk.qcow2" "$RUN/disk.qcow2"
chown codeqlvm:codeqlvm "$RUN/seed.iso" "$RUN/disk.qcow2"

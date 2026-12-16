#!/usr/bin/env bash
# Runs as root from codeql-vm.service (ExecStartPre=+). Creates a fresh JIT
# runner configuration and resets the VM disk overlay before every boot.
set -euo pipefail
BASE=/var/lib/codeql-vm
KEY=/etc/flint-codeql/app.pem
APP_ID=6251607
INSTALLATION_ID=193713438
REPO=socir9/Flint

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
packages: [libicu74]
users:
  - name: runner
    shell: /bin/bash
    lock_passwd: true
write_files:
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
  - systemctl daemon-reload
  - systemctl enable --now codeql-jit-runner.service
CLOUD
sed -i "s|__JIT__|$jit|" "$tmp/user-data"
printf 'instance-id: codeql-%s\nlocal-hostname: codeql-runner\n' "$(date +%s)" > "$tmp/meta-data"

cloud-localds "$BASE/seed.iso" "$tmp/user-data" "$tmp/meta-data"
chown codeqlvm:codeqlvm "$BASE/seed.iso"
rm -f "$BASE/disk.qcow2"
qemu-img create -f qcow2 -F qcow2 -b "$BASE/base.img" "$BASE/disk.qcow2" 120G >/dev/null
chown codeqlvm:codeqlvm "$BASE/disk.qcow2"

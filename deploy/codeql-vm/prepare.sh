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

# ExecStartPre inherits the VM network namespace; GitHub is only reachable
# through the egress proxy.
export HTTP_PROXY=http://10.200.0.1:3128
export HTTPS_PROXY=http://10.200.0.1:3128
export NO_PROXY=

[ -d "$RUN" ] && [ ! -L "$RUN" ] || { echo "Unsafe run directory"; exit 1; }
admin_key=$(cat /home/scr/codeql-vm/vm_key.pub)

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
    -d "{\"name\":\"technolutions-codeql-rust-$(date +%s)\",\"runner_group_id\":1,\"labels\":[\"self-hosted\",\"linux\",\"x64\",\"codeql-rust\",\"technolutions\"],\"work_folder\":\"_work\"}" \
    | python3 -c 'import json,sys; print(json.load(sys.stdin)["encoded_jit_config"])')

cat > "$tmp/user-data" <<'CLOUD'
#cloud-config
hostname: codeql-runner
manage_resolv_conf: true
resolv_conf:
  nameservers: ['10.200.0.1']
apt:
  http_proxy: http://10.200.0.1:3128
  https_proxy: http://10.200.0.1:3128
packages: [libicu74, nftables, build-essential]
users:
  - name: vmadmin
    groups: [sudo]
    shell: /bin/bash
    sudo: ALL=(ALL) NOPASSWD:ALL
    ssh_authorized_keys:
      - __ADMIN_KEY__
  - name: runner
    shell: /bin/bash
    lock_passwd: true
bootcmd:
  - mkdir -p /etc/codeql /usr/local/bin /opt/actions-runner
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
    defer: true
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
  - path: /etc/nftables.conf
    permissions: '0644'
    content: |
      flush ruleset
      table inet guest {
        chain input {
          type filter hook input priority 0; policy drop;
          iif lo accept
          ct state established,related accept
          udp dport 68 accept
          tcp dport 22 accept
          icmp type echo-request accept
        }
        chain output {
          type filter hook output priority 0; policy drop;
          oif lo accept
          ct state established,related accept
          udp dport 67 accept
          ip daddr 10.200.0.1 udp dport 53 accept
          ip daddr 10.200.0.1 tcp dport 3128 accept
          ip daddr 10.0.3.3 udp dport 53 accept
        }
      }
  - path: /usr/local/bin/bootstrap-jit
    permissions: '0755'
    content: |
      #!/bin/bash
      set -euxo pipefail
      export HTTP_PROXY=http://10.200.0.1:3128
      export HTTPS_PROXY=http://10.200.0.1:3128
      ip -4 addr
      ip -4 route
      cat /etc/resolv.conf
      id runner
      mkdir -p /mnt /opt/actions-runner
      mount -t 9p -o trans=virtio,version=9p2000.L,ro runner-tools /mnt
      cp -a /mnt/. /opt/actions-runner/
      chown -R runner:runner /opt/actions-runner
      if [ ! -x /home/runner/.cargo/bin/rustc ]; then
          runuser -u runner -- env HTTP_PROXY="$HTTP_PROXY" HTTPS_PROXY="$HTTPS_PROXY" \
              bash -c 'curl --proto "=https" --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain 1.98.0'
      fi
      # The firewall must be active before the runner starts; any error aborts.
      nft -f /etc/nftables.conf
      systemctl daemon-reload
      systemctl enable --now codeql-jit-runner.service
runcmd:
  - /usr/local/bin/bootstrap-jit
CLOUD
sed -i -e "s|__JIT__|$jit|" -e "s|__ADMIN_KEY__|$admin_key|" "$tmp/user-data"
printf 'instance-id: codeql-%s\nlocal-hostname: codeql-runner\n' "$(date +%s)" > "$tmp/meta-data"
cat > "$tmp/network-config" <<'NET'
version: 2
ethernets:
  all-en:
    match:
      name: "en*"
    addresses: [10.0.3.15/24]
    routes:
      - to: default
        via: 10.0.3.2
    nameservers:
      addresses: [10.200.0.1]
NET

cloud-localds -N "$tmp/network-config" "$tmp/seed.iso" "$tmp/user-data" "$tmp/meta-data"
qemu-img create -f qcow2 -F qcow2 -b "$IMG" "$tmp/disk.qcow2" 120G >/dev/null
rm -f "$RUN/seed.iso" "$RUN/disk.qcow2"
mv -T "$tmp/seed.iso" "$RUN/seed.iso"
mv -T "$tmp/disk.qcow2" "$RUN/disk.qcow2"
chown codeqlvm:codeqlvm "$RUN/seed.iso" "$RUN/disk.qcow2"

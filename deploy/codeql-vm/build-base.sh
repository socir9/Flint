#!/usr/bin/env bash
# Bake Rust, the runner binaries and VM dependencies into a new base image.
# Run as root on technolutions after install.sh has created the namespaces.
# The resulting image contains no JIT or runner credentials.
set -euo pipefail
BASE=/var/lib/codeql-vm
RUN=$BASE/run
IMG=$BASE/base/base.img
WAN=enp5s0
tmp=$(mktemp -d /var/lib/codeql-vm/build.XXXXXX)
chgrp codeqlvm "$tmp"; chmod 750 "$tmp"
pid=
cleanup() { [ -n "$pid" ] && kill "$pid" 2>/dev/null || true; rm -rf "$tmp"; }
trap cleanup EXIT

admin_key=$(cat /home/scr/codeql-vm/vm_key.pub)
cat > "$tmp/user-data" <<CLOUD
#cloud-config
hostname: codeql-base
manage_resolv_conf: true
resolv_conf:
  nameservers: ['10.200.0.1']
http_proxy: http://10.200.0.1:3128
https_proxy: http://10.200.0.1:3128
apt:
  http_proxy: http://10.200.0.1:3128
  https_proxy: http://10.200.0.1:3128
packages: [libicu74, nftables, curl, git, jq, zstd, build-essential]
users:
  - name: runner
    shell: /bin/bash
    lock_passwd: true
bootcmd:
  - mkdir -p /mnt /opt/actions-runner
write_files:
  - path: /etc/nftables.conf
    content: |
      flush ruleset
      table inet guest {
        chain input { type filter hook input priority 0; policy drop;
          iif lo accept; ct state established,related accept; udp dport 68 accept; tcp dport 22 accept; icmp type echo-request accept; }
        chain output { type filter hook output priority 0; policy drop;
          oif lo accept; ct state established,related accept; udp dport 67 accept;
          ip daddr 10.200.0.1 udp dport 53 accept; ip daddr 10.200.0.1 tcp dport 3128 accept; }
      }
runcmd:
  - mount -t 9p -o trans=virtio,version=9p2000.L,ro runner-tools /mnt
  - cp -a /mnt/. /opt/actions-runner/ && chown -R runner:runner /opt/actions-runner
  - runuser -u runner -- env HTTP_PROXY=http://10.200.0.1:3128 HTTPS_PROXY=http://10.200.0.1:3128 bash -c 'curl --proto "=https" --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain 1.98.0'
  - nft -f /etc/nftables.conf
  - poweroff
CLOUD
printf 'instance-id: codeql-base\nlocal-hostname: codeql-base\n' > "$tmp/meta-data"
cat > "$tmp/network-config" <<'NET'
version: 2
ethernets:
  all-en:
    match:
      name: "en*"
    dhcp4: true
NET
cloud-localds -N "$tmp/network-config" "$tmp/seed.iso" "$tmp/user-data" "$tmp/meta-data"
qemu-img create -f qcow2 -F qcow2 -b "$IMG" "$tmp/disk.qcow2" 120G >/dev/null
chown -R codeqlvm:codeqlvm "$tmp"

ip netns exec codeql-vm runuser -u codeqlvm -- qemu-system-x86_64 \
    -name codeql-base -machine q35 -enable-kvm -cpu host -smp 16 -m 40960 \
    -drive file="$tmp/disk.qcow2",if=virtio,cache=none,discard=unmap \
    -drive file="$tmp/seed.iso",if=virtio,format=raw,readonly=on \
    -virtfs local,path="$BASE/runner",mount_tag=runner-tools,security_model=none,readonly=on \
    -netdev user,id=net0,net=10.0.3.0/24,host=10.0.3.2,dhcpstart=10.0.3.15 \
    -device virtio-net-pci,netdev=net0 \
    -display none -serial file:"$tmp/serial.log" -rtc base=utc &
pid=$!
wait $pid
pid=
cp "$IMG" "$IMG.before-rust"
qemu-img convert -O qcow2 "$tmp/disk.qcow2" "$tmp/base-rust.qcow2"
chown root:root "$tmp/base-rust.qcow2"
mv -T "$tmp/base-rust.qcow2" "$IMG"
cp "$tmp/serial.log" /root/codeql-base-serial.log 2>/dev/null || true
echo "New base image installed. Previous image: $IMG.before-rust"
echo "Serial log: /root/codeql-base-serial.log"

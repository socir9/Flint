#!/bin/sh
set -eu
umask 077
image=debian-12-generic-amd64-20260923-2610.qcow2
expected=b789a983661b93ae280dcebbcecc425e7a05f15ab4a60d08e0bf130759a4f84dd26de39bd0e77e33b3f513910e5c5e84bdb335324b5138b4c43a0899a1733455
mkdir -p /tmp/guest/keys
if [ ! -f "/tmp/guest/$image" ]; then
  curl --fail --location --retry 3 --max-time 600 \
    "https://cloud.debian.org/images/cloud/bookworm/20260923-2610/$image" \
    --output "/tmp/guest/$image.partial"
  mv "/tmp/guest/$image.partial" "/tmp/guest/$image"
fi
printf '%s  %s\n' "$expected" "/tmp/guest/$image" | sha512sum --check
ssh-keygen -q -t ed25519 -N '' -f /tmp/guest/keys/id_ed25519
printf 'instance-id: orbit-virtual-camera-1\nlocal-hostname: orbit-virtual-camera\n' >/tmp/guest/meta-data
printf '#cloud-config\nssh_pwauth: false\ndisable_root: true\nusers:\n  - name: tester\n    groups: [sudo, video]\n    sudo: ALL=(ALL) NOPASSWD:ALL\n    shell: /bin/bash\n    ssh_authorized_keys:\n      - %s\n' "$(cat /tmp/guest/keys/id_ed25519.pub)" >/tmp/guest/user-data
genisoimage -quiet -output /tmp/guest/seed.iso -volid CIDATA -joliet -rock \
  /tmp/guest/user-data /tmp/guest/meta-data
qemu-img create -q -f qcow2 -F qcow2 -b "/tmp/guest/$image" /tmp/guest/overlay.qcow2
printf 'QEMU TCG boot: Debian 12 20260923-2610; guest RAM 1792M; vCPUs 2; SSH 127.0.0.1:2222 inside container only\n'
exec qemu-system-x86_64 -accel tcg,thread=multi -smp 2 -m 1792M \
  -display none -monitor none -serial stdio -vga none -audio none \
  -drive "file=/tmp/guest/overlay.qcow2,format=qcow2,if=virtio" \
  -drive file=/tmp/guest/seed.iso,format=raw,media=cdrom \
  -nic user,model=virtio-net-pci,hostfwd=tcp:127.0.0.1:2222-:22 \
  -device virtio-rng-pci -no-reboot
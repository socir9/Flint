#!/usr/bin/env bash
# Runs as codeqlvm inside the codeql-vm network namespace.
set -euo pipefail
BASE=/var/lib/codeql-vm
RUN=$BASE/run
VM_CPUS=16
VM_MEM_MB=40960
CACHE=${CACHE:-none}
AIO=${AIO:-threads}

exec qemu-system-x86_64 \
    -name codeql-vm \
    -machine q35 \
    -enable-kvm -cpu host -smp "$VM_CPUS" -m "$VM_MEM_MB" \
    -drive file="$RUN/disk.qcow2",if=virtio,cache="$CACHE",aio="$AIO",discard=unmap \
    -drive file="$RUN/seed.iso",if=virtio,format=raw,readonly=on \
    -virtfs local,path="$BASE/runner",mount_tag=runner-tools,security_model=none,readonly=on \
    -netdev user,id=net0,net=10.0.3.0/24,host=10.0.3.2,dhcpstart=10.0.3.15,hostfwd=tcp:127.0.0.1:2222-:22 \
    -device virtio-net-pci,netdev=net0 \
    -display none \
    -serial file:"$RUN/serial.log" \
    -monitor unix:"$RUN/monitor.sock",server,nowait \
    -rtc base=utc

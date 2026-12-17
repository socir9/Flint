#!/usr/bin/env bash
# Short performance experiments for the CodeQL VM. Run as root on technolutions.
# Usage: perf-experiments.sh [runtime|cache]
# Never touches production services; only codeql-vm.service is restarted.
set -euo pipefail
[ "$(id -u)" = 0 ] || { echo "root required (sudo)"; exit 1; }
MODE=${1:-runtime}
OUT=/home/scr/codeql-benchmark/perf-results
mkdir -p "$OUT"
CSV=$OUT/$(date +%Y%m%d-%H%M%S)-$MODE.csv
echo "phase,nice,ionice,affinity,cache,cpu_sha256,cpu_mhz,mem_write,disk_write,disk_read" > "$CSV"
PID=$(pgrep -x qemu-system-x86 | head -1)
[ -n "$PID" ] || { echo "VM not running"; exit 1; }
KEY=/home/scr/codeql-vm/vm_key
KH=/home/scr/codeql-vm/known_hosts
LAUNCH=/usr/local/libexec/codeql-vm/launch.sh

vmsh() {
    ssh -o BatchMode=yes -o StrictHostKeyChecking=accept-new -o UserKnownHostsFile="$KH" \
        -o ConnectTimeout=5 -o IdentitiesOnly=yes -i "$KEY" -p 2222 vmadmin@127.0.0.1 "$@"
}
vmsh true || { echo "VM SSH unavailable"; exit 1; }

SAVE_NICE=$(ps -o ni= -p "$PID" | tr -d ' ')
SAVE_AFF=$(taskset -pc "$PID" | awk -F': ' '{print $2}')
SAVE_IO=$(ionice -p "$PID")

restore_io() {
    case "$SAVE_IO" in
        none*) ionice -c 0 -p "$PID" >/dev/null 2>&1 || true ;;
        best-effort*) ionice -c 2 -n "$(echo "$SAVE_IO" | awk '{print $3}')" -p "$PID" ;;
        idle*) ionice -c 3 -p "$PID" ;;
        realtime*) ionice -c 1 -n "$(echo "$SAVE_IO" | awk '{print $3}')" -p "$PID" ;;
    esac
}
restore() {
    renice -n "$SAVE_NICE" -p "$PID" >/dev/null 2>&1 || true
    restore_io
    taskset -pc "$SAVE_AFF" "$PID" >/dev/null 2>&1 || true
}
trap restore EXIT

vm_bench() {
    vmsh 'bash -s' <<'EOS'
set -e
cpu=$(openssl speed -seconds 2 -evp sha256 2>/dev/null | tail -1 | awk '{print $NF}')
dd if=/dev/zero of=/dev/shm/b bs=1M count=1024 conv=fsync 2>/dev/null
mem=$(dd if=/dev/zero of=/dev/shm/b bs=1M count=1024 conv=fsync 2>&1 | tail -1 | awk '{print $(NF-1), $NF}')
dd if=/dev/zero of=/home/runner/b bs=1M count=512 oflag=direct conv=fsync 2>/dev/null
dw=$(dd if=/dev/zero of=/home/runner/b bs=1M count=512 oflag=direct conv=fsync 2>&1 | tail -1 | awk '{print $(NF-1), $NF}')
dr=$(dd if=/home/runner/b of=/dev/null bs=1M iflag=direct 2>&1 | tail -1 | awk '{print $(NF-1), $NF}')
rm -f /home/runner/b /dev/shm/b
mhz=$(awk -F: "/MHz/{s+=\$2;n++} END{printf \"%.0f\", s/n}" /proc/cpuinfo)
echo "$cpu|$mhz|$mem|$dw|$dr"
EOS
}

record() {
    local phase=$1 nice=$2 io=$3 aff=$4 cache=$5
    IFS='|' read -r cpu mhz mem dw dr <<< "$(vm_bench)"
    echo "$phase,$nice,$io,$aff,$cache,$cpu,$mhz,$mem,$dw,$dr" >> "$CSV"
    echo "$phase nice=$nice ionice=$io aff=$aff cache=$cache => cpu=$cpu mhz=$mhz mem=$mem dw=$dw dr=$dr"
}

if [ "$MODE" = runtime ]; then
    for nice in 19 10 5 0; do
        for io in 7 4 default; do
            renice -n "$nice" -p "$PID" >/dev/null
            if [ "$io" = default ]; then ionice -c 0 -p "$PID" 2>/dev/null || true; else ionice -c 2 -n "$io" -p "$PID"; fi
            taskset -pc 0-15 "$PID" >/dev/null
            sleep 2
            record runtime "$nice" "$io" "0-15" "none"
        done
    done
    for aff in 0-39 0-15; do
        renice -n 19 -p "$PID" >/dev/null
        ionice -c 2 -n 7 -p "$PID"
        taskset -pc "$aff" "$PID" >/dev/null
        sleep 2
        record affinity 19 7 "$aff" "none"
    done
fi

if [ "$MODE" = cache ]; then
    cp -a "$LAUNCH" "$LAUNCH.perf-backup"
    restore_cache() {
        cp -a "$LAUNCH.perf-backup" "$LAUNCH"
        rm -f "$LAUNCH.perf-backup"
        systemctl restart codeql-vm.service || true
    }
    trap 'restore_cache; restore' EXIT
    for cache in none writeback; do
        sed -i -E "s/cache=[^, ]*/cache=$cache/" "$LAUNCH"
        systemctl restart codeql-vm.service
        for _ in $(seq 1 60); do vmsh true 2>/dev/null && break; sleep 5; done
        vmsh true || { echo "VM did not come back for cache=$cache"; exit 1; }
        sleep 10
        record cache 19 7 "0-15" "$cache"
    done
fi

echo "RESULTS: $CSV"

#!/usr/bin/env bash
# Short CodeQL VM performance experiments. Run as root on technolutions.
# Usage: perf-experiments.sh [runtime|cache|all]
# Only codeql-vm.service is restarted; production services are untouched.
set -euo pipefail
[ "$(id -u)" = 0 ] || { echo "root required (sudo)"; exit 1; }
MODE=${1:-runtime}
NS=codeql-vm
SVC=codeql-vm.service
KEY=/home/scr/codeql-vm/vm_key
LAUNCH=/usr/local/libexec/codeql-vm/launch.sh
OUT=/home/scr/codeql-benchmark/perf-results
mkdir -p "$OUT"
CSV=$OUT/$(date +%Y%m%d-%H%M%S)-$MODE.csv
echo "phase,nice,ionice,affinity,cache,aio,cpu_score,cpu_mhz,mem_write_mb_s,seq_read_mb_s,seq_write_mb_s,rand_read_iops,rand_write_iops,rand_read_lat_us,rand_write_lat_us,load1,mem_avail_mb,swap_mb,psi_io,prod_unhealthy,health_http" > "$CSV"

vm_ssh() {
    ip netns exec "$NS" ssh -F /dev/null -o BatchMode=yes -o StrictHostKeyChecking=no \
        -o UserKnownHostsFile=/dev/null -o LogLevel=ERROR -o ConnectTimeout=8 \
        -o IdentitiesOnly=yes -i "$KEY" -p 2222 vmadmin@127.0.0.1 "$@"
}
qemu_pid() {
    local pid
    pid=$(systemctl show -p MainPID --value "$SVC")
    [ "$pid" -gt 0 ] 2>/dev/null || { echo "codeql-vm.service has no MainPID"; exit 1; }
    grep -q qemu /proc/"$pid"/comm || { echo "MainPID $pid is not QEMU"; exit 1; }
    echo "$pid"
}
PID=$(qemu_pid)
vm_ssh true || { echo "VM SSH unavailable through $NS"; exit 1; }
if vm_ssh 'pgrep -f Runner.Worker >/dev/null'; then
    echo "A GitHub Actions job is running in the VM; aborting."; exit 1
fi

prod() {
    local load mem swap psi unhealthy health
    load=$(cut -d' ' -f1 /proc/loadavg)
    mem=$(awk '/MemAvailable/{print int($2/1024)}' /proc/meminfo)
    swap=$(awk '/SwapTotal/{t=$2}/SwapFree/{f=$2}END{print int((t-f)/1024)}' /proc/meminfo)
    psi=$(awk '$1=="some"{split($2,a,"=");print a[2]}' /proc/pressure/io 2>/dev/null)
    unhealthy=$(docker ps --filter health=unhealthy -q | wc -l)
    health=$(curl -sk -m 5 -o /dev/null -w '%{http_code}' https://127.0.0.1/api/v1/health/ready 2>/dev/null || true)
    echo "$load,$mem,$swap,$psi,$unhealthy,$health"
}

STATE=$(mktemp)
for t in /proc/"$PID"/task/*; do
    tid=${t##*/}
    echo "$tid|$(ps -o ni= -p "$tid" | tr -d ' ')|$(taskset -pc "$tid" | awk -F': ' '{print $2}')|$(ionice -p "$tid")" >> "$STATE"
done
restore_threads() {
    while IFS='|' read -r tid ni aff io; do
        renice -n "$ni" -p "$tid" >/dev/null 2>&1 || true
        taskset -pc "$aff" "$tid" >/dev/null 2>&1 || true
        case "$io" in
            best-effort*) ionice -c 2 -n "$(echo "$io" | awk '{print $3}')" -p "$tid" 2>/dev/null || true ;;
            idle*) ionice -c 3 -p "$tid" 2>/dev/null || true ;;
            realtime*) ionice -c 1 -n "$(echo "$io" | awk '{print $3}')" -p "$tid" 2>/dev/null || true ;;
            *) ionice -c 0 -p "$tid" 2>/dev/null || true ;;
        esac
    done < "$STATE"
}
cache_restore() { [ -f "$LAUNCH.perf-backup" ] && cp -a "$LAUNCH.perf-backup" "$LAUNCH" && rm -f "$LAUNCH.perf-backup"; }
trap 'restore_threads; cache_restore; rm -f "$STATE"' EXIT

apply_threads() {
    local nice=$1 io=$2 aff=$3 tid
    for t in /proc/"$PID"/task/*; do
        tid=${t##*/}
        renice -n "$nice" -p "$tid" >/dev/null
        if [ "$io" = default ]; then ionice -c 0 -p "$tid" 2>/dev/null || true; else ionice -c 2 -n "$io" -p "$tid"; fi
        taskset -pc "$aff" "$tid" >/dev/null
    done
}

vm_prepare_once() {
    vm_ssh 'command -v fio >/dev/null || (export HTTP_PROXY=http://10.200.0.1:3128 HTTPS_PROXY=http://10.200.0.1:3128; sudo apt-get update -qq && sudo apt-get install -y -qq fio)'
}

vm_bench() {
    vm_ssh 'bash -s' <<'EOS'
set -e
cpu=$(openssl speed -seconds 2 -evp sha256 2>/dev/null | tail -1 | awk '{print $NF}')
mhz=$(awk -F: "/MHz/{s+=\$2;n++} END{printf \"%.0f\", s/n}" /proc/cpuinfo)
dd if=/dev/zero of=/dev/shm/b bs=1M count=1024 conv=fsync 2>/dev/null
mem=$(dd if=/dev/zero of=/dev/shm/b bs=1M count=1024 conv=fsync 2>&1 | tail -1 | awk '{print $(NF-1)}')
rm -f /dev/shm/b
fio --name=seqread --filename=/home/runner/fio.data --rw=read --bs=1M --size=512M --direct=1 --iodepth=8 --runtime=8 --time_based --output-format=json --output=/tmp/f1.json >/dev/null 2>&1 || true
fio --name=seqwrite --filename=/home/runner/fio.data --rw=write --bs=1M --size=512M --direct=1 --iodepth=8 --runtime=8 --time_based --output-format=json --output=/tmp/f2.json >/dev/null 2>&1 || true
fio --name=randread --filename=/home/runner/fio.data --rw=randread --bs=4k --size=512M --direct=1 --iodepth=32 --runtime=8 --time_based --output-format=json --output=/tmp/f3.json >/dev/null 2>&1 || true
fio --name=randwrite --filename=/home/runner/fio.data --rw=randwrite --bs=4k --size=512M --direct=1 --iodepth=32 --runtime=8 --time_based --output-format=json --output=/tmp/f4.json >/dev/null 2>&1 || true
rm -f /home/runner/fio.data
python3 - <<'PY'
import json
def job(p):
    try:
        j=json.load(open(p))["jobs"][0]
        return j["read"]["bw_bytes"]/1048576 if j["read"]["bw_bytes"] else j["write"]["bw_bytes"]/1048576, j["read"]["iops"] or j["write"]["iops"], (j["read"]["clat_ns"]["percentile"]["99.000000"] or j["write"]["clat_ns"]["percentile"]["99.000000"])/1000
    except Exception:
        return 0,0,0
sr=job("/tmp/f1.json"); sw=job("/tmp/f2.json"); rr=job("/tmp/f3.json"); rw=job("/tmp/f4.json")
print(f"{cpu}|{mhz}|{mem}|{sr[0]:.1f}|{sw[0]:.1f}|{rr[1]:.0f}|{rw[1]:.0f}|{rr[2]:.0f}|{rw[2]:.0f}")
PY
EOS
}

record() {
    local phase=$1 nice=$2 io=$3 aff=$4 cache=$5 aio=$6
    local p b
    p=$(prod)
    b=$(vm_bench)
    echo "$phase,$nice,$io,$aff,$cache,$aio,$b,$p" >> "$CSV"
    echo "$phase nice=$nice io=$io aff=$aff cache=$cache aio=$aio => $b | prod $p"
}

vm_prepare_once

if [ "$MODE" = runtime ] || [ "$MODE" = all ]; then
    for nice in 19 10 5 0; do for io in 7 4 default; do
        apply_threads "$nice" "$io" 0-15; sleep 2; record runtime "$nice" "$io" 0-15 none threads
    done; done
    for aff in 0-39 0-15; do apply_threads 19 7 "$aff"; sleep 2; record affinity 19 7 "$aff" none threads; done
fi

if [ "$MODE" = cache ] || [ "$MODE" = all ]; then
    cp -a "$LAUNCH" "$LAUNCH.perf-backup"
    for combo in "none:threads" "none:native" "none:io_uring" "writeback:threads"; do
        cache=${combo%%:*}; aio=${combo##*:}
        sed -i -E "s/cache=[^, ]*(,aio=[^, ]*)?/cache=$cache,aio=$aio/" "$LAUNCH"
        systemctl restart "$SVC"
        ok=0
        for _ in $(seq 1 90); do if vm_ssh true 2>/dev/null; then ok=1; break; fi; sleep 5; done
        if [ "$ok" = 1 ]; then sleep 5; record cache 19 7 0-15 "$cache" "$aio"; else echo "$cache/$aio failed to boot" >> "$CSV"; fi
    done
fi

echo "RESULTS: $CSV"

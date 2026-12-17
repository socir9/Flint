#!/usr/bin/env bash
# Short CodeQL VM performance experiments. Run as root on technolutions.
# Usage: perf-experiments.sh [runtime|cache|all]
# Only codeql-vm.service is restarted; production services are untouched.
set -euo pipefail
if [ "${PERF_TEST_SOURCE:-0}" != 1 ] && [ "$(id -u)" != 0 ]; then echo "root required (sudo)"; exit 1; fi
MODE=${1:-runtime}
NS=${NS:-codeql-vm}
SVC=${SVC:-codeql-vm.service}
KEY=${KEY:-/home/scr/codeql-vm/vm_key}
SERIAL=${SERIAL:-/var/lib/codeql-vm/run/serial.log}
LAUNCH=${LAUNCH:-/usr/local/libexec/codeql-vm/launch.sh}
DIR=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
OUT=${OUT:-/home/scr/codeql-benchmark/perf-results}
mkdir -p "$OUT"
CSV=$OUT/$(date +%Y%m%d-%H%M%S)-$MODE.csv
echo "phase,nice,ionice,affinity,cache,aio,cpu_score,cpu_mhz,mem_write_mb_s,seq_read_mb_s,seq_write_mb_s,rand_read_iops,rand_write_iops,rand_read_lat_us,rand_write_lat_us,load1,mem_avail_mb,swap_mb,psi_io,prod_unhealthy" > "$CSV"

KH=$(mktemp)
STATE=""
PID=""
PAUSED=0
MON_PID=""
ABORT=$OUT/abort.$$
MON_STOP=$OUT/mon-stop.$$
PROD_LOG=$OUT/prod-$(basename "$CSV")

cleanup() {
    set +e
    [ -n "$MON_PID" ] && touch "$MON_STOP" && wait "$MON_PID" 2>/dev/null
    restore_threads
    resume_listener
    if [ -f "$LAUNCH.perf-backup" ]; then
        cp -a "$LAUNCH.perf-backup" "$LAUNCH"
        rm -f "$LAUNCH.perf-backup"
        systemctl restart "$SVC"
        wait_vm || true
        verify_hostkey || true
    fi
    rm -f "$KH" "$STATE" "$ABORT" "$MON_STOP"
}
trap cleanup EXIT

prod_line() {
    local load mem swap psi unhealthy
    load=$(cut -d' ' -f1 /proc/loadavg)
    mem=$(awk '/MemAvailable/{print int($2/1024)}' /proc/meminfo)
    swap=$(awk '/SwapTotal/{t=$2}/SwapFree/{f=$2}END{print int((t-f)/1024)}' /proc/meminfo)
    psi=$(awk '$1=="some"{split($2,a,"=");print a[2]+0}' /proc/pressure/io 2>/dev/null)
    unhealthy=$(docker ps --filter health=unhealthy -q | wc -l)
    echo "$load,$mem,$swap,$psi,$unhealthy"
}
start_monitor() {
    rm -f "$ABORT" "$MON_STOP"
    (
        while [ ! -f "$MON_STOP" ]; do
            line=$(prod_line)
            echo "$(date -Is),$line" >> "$PROD_LOG"
            IFS=, read -r load mem swap psi unhealthy <<< "$line"
            if [ "$unhealthy" -gt 0 ] || [ "$mem" -lt 8192 ] || awk -v v="$psi" 'BEGIN{exit !(v+0>50)}' || awk -v v="$load" 'BEGIN{exit !(v+0>38)}'; then
                echo "$line" > "$ABORT"
                exit 0
            fi
            sleep 5
        done
    ) &
    MON_PID=$!
}
stop_monitor() {
    if [ -n "$MON_PID" ]; then touch "$MON_STOP"; wait "$MON_PID" 2>/dev/null || true; MON_PID=""; fi
}
check_abort() {
    if [ -f "$ABORT" ]; then echo "ABORT: production threshold reached ($(cat "$ABORT"))"; exit 1; fi
}

qemu_pid() {
    local pid
    pid=$(systemctl show -p MainPID --value "$SVC")
    [ "$pid" -gt 0 ] 2>/dev/null || { echo "codeql-vm.service has no MainPID"; exit 1; }
    grep -q qemu /proc/"$pid"/comm || { echo "MainPID $pid is not QEMU"; exit 1; }
    echo "$pid"
}
wait_vm() {
    local _
    for _ in $(seq 1 90); do
        if ip netns exec "$NS" ssh -F /dev/null -o BatchMode=yes -o StrictHostKeyChecking=no \
            -o UserKnownHostsFile=/dev/null -o LogLevel=ERROR -o ConnectTimeout=5 \
            -o IdentitiesOnly=yes -i "$KEY" -p 2222 vmadmin@127.0.0.1 true 2>/dev/null; then
            return 0
        fi
        sleep 5
    done
    return 1
}
scan_hostkey() {
    ip netns exec "$NS" ssh-keyscan -t ed25519 -p 2222 127.0.0.1 2>/dev/null
}
verify_hostkey() {
    local scan fp_scan fp_serial
    : > "$KH"
    scan=$(scan_hostkey) || return 1
    [ -n "$scan" ] || return 1
    fp_scan=$(printf '%s\n' "$scan" | ssh-keygen -lf - | awk '{print $2}')
    fp_serial=$(grep -aoE 'SHA256:[A-Za-z0-9+/=]+ [^ ]+ \(ED25519\)' "$SERIAL" 2>/dev/null | tail -1 | awk '{print $1}')
    # cloud-init prints the key comment as root@codeql-runner; compare only the
    # fingerprint so a hostname change cannot break verification.
    [ -n "$fp_serial" ] && [ "$fp_serial" = "$fp_scan" ] || return 1
    printf '%s\n' "$scan" >> "$KH"
}
vm_ssh() {
    ip netns exec "$NS" ssh -F /dev/null -o BatchMode=yes -o StrictHostKeyChecking=yes \
        -o UserKnownHostsFile="$KH" -o LogLevel=ERROR -o ConnectTimeout=8 \
        -o IdentitiesOnly=yes -i "$KEY" -p 2222 vmadmin@127.0.0.1 "$@"
}
pause_listener() {
    vm_ssh 'pgrep -f Runner.Listener >/dev/null'
    vm_ssh 'sudo pkill -STOP -x Runner.Listener'
    # shellcheck disable=SC2016 # expanded by the remote shell
    vm_ssh 'for p in $(pgrep -f Runner.Listener); do [ "$(awk "{print \$3}" /proc/$p/stat)" = T ] || exit 1; done'
    if vm_ssh 'pgrep -f Runner.Worker >/dev/null'; then
        echo "a job was accepted while pausing the runner"; exit 1
    fi
    PAUSED=1
}
resume_listener() {
    if [ "$PAUSED" = 1 ]; then
        vm_ssh 'if pgrep -f Runner.Listener >/dev/null; then sudo pkill -CONT -f Runner.Listener; fi'
        PAUSED=0
    fi
}

save_threads() {
    STATE=$(mktemp)
    for t in /proc/"$PID"/task/*; do
        tid=${t##*/}
        echo "$tid|$(ps -o ni= -p "$tid" | tr -d ' ')|$(taskset -pc "$tid" | awk -F': ' '{print $2}')|$(ionice -p "$tid")" >> "$STATE"
    done
}
restore_threads() {
    [ -n "$STATE" ] && [ -f "$STATE" ] || return 0
    if [ -z "$PID" ] || [ ! -d /proc/"$PID" ]; then rm -f "$STATE"; STATE=""; return 0; fi
    while IFS='|' read -r tid ni aff io; do
        [ -d /proc/"$tid" ] || continue
        renice -n "$ni" -p "$tid" >/dev/null 2>&1 || true
        taskset -pc "$aff" "$tid" >/dev/null 2>&1 || true
        case "$io" in
            best-effort*) ionice -c 2 -n "$(echo "$io" | awk '{print $3}')" -p "$tid" 2>/dev/null || true ;;
            idle*) ionice -c 3 -p "$tid" 2>/dev/null || true ;;
            realtime*) ionice -c 1 -n "$(echo "$io" | awk '{print $3}')" -p "$tid" 2>/dev/null || true ;;
            *) ionice -c 0 -p "$tid" 2>/dev/null || true ;;
        esac
    done < "$STATE"
    rm -f "$STATE"
    STATE=""
}
apply_threads() {
    local nice=$1 io=$2 aff=$3 tid
    for t in /proc/"$PID"/task/*; do
        tid=${t##*/}
        renice -n "$nice" -p "$tid" >/dev/null
        if [ "$io" = default ]; then ionice -c 0 -p "$tid" 2>/dev/null || true; else ionice -c 2 -n "$io" -p "$tid"; fi
        taskset -pc "$aff" "$tid" >/dev/null
    done
}

actual_thread() {
    local t
    t=$(find /proc/"$PID"/task -mindepth 1 -maxdepth 1 | head -1)
    t=${t##*/}
    echo "$(ps -o ni= -p "$t" | tr -d ' '),$(taskset -pc "$t" | awk -F': ' '{print $2}'),$(ionice -p "$t" | awk '{print $1$3}')"
}

vm_prepare() {
    vm_ssh 'cat > /tmp/fio_parse.py' < "$DIR/fio_parse.py"
    # shellcheck disable=SC2016 # expanded by the remote shell inside the VM
    vm_ssh 'command -v fio >/dev/null || { export HTTP_PROXY=http://10.200.0.1:3128 HTTPS_PROXY=http://10.200.0.1:3128; sudo env HTTP_PROXY=$HTTP_PROXY HTTPS_PROXY=$HTTPS_PROXY apt-get update -qq && sudo env HTTP_PROXY=$HTTP_PROXY HTTPS_PROXY=$HTTPS_PROXY apt-get install -y -qq fio; }'
}
vm_bench() {
    vm_ssh 'bash -s' <<'EOS'
set -euo pipefail
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cpu=$(openssl speed -seconds 2 -evp sha256 2>/dev/null | tail -1 | awk '{print $NF}')
mhz=$(awk -F: '/MHz/{s+=$2;n++} END{printf "%.0f", s/n}' /proc/cpuinfo)
mem=$(dd if=/dev/zero of=/dev/shm/b bs=1M count=1024 conv=fsync 2>&1 | tail -1 | awk '{printf "%.1f", $1/($(NF-3))/1048576}')
rm -f /dev/shm/b
fio --name=seqwrite --filename="$work/fio.data" --rw=write --bs=1M --size=512M --direct=1 --iodepth=8 --runtime=8 --time_based --output-format=json --output="$work/f2.json" >/dev/null
fio --name=seqread --filename="$work/fio.data" --rw=read --bs=1M --size=512M --direct=1 --iodepth=8 --runtime=8 --time_based --output-format=json --output="$work/f1.json" >/dev/null
fio --name=randread --filename="$work/fio.data" --rw=randread --bs=4k --size=512M --direct=1 --iodepth=32 --runtime=8 --time_based --output-format=json --output="$work/f3.json" >/dev/null
fio --name=randwrite --filename="$work/fio.data" --rw=randwrite --bs=4k --size=512M --direct=1 --iodepth=32 --runtime=8 --time_based --output-format=json --output="$work/f4.json" >/dev/null
echo "$cpu,$mhz,$mem,$(python3 /tmp/fio_parse.py "$work")"
EOS
}
qemu_opts() {
    tr '\0' '\n' < /proc/"$PID"/cmdline | grep -oE 'cache=[^, ]+|aio=[^, ]+' | paste -sd, -
}
record() {
    local phase=$1 nice=$2 io=$3 aff=$4 cache=$5 aio=$6 bench prod
    check_abort
    bench=$(vm_bench)
    check_abort
    prod=$(prod_line)
    echo "$phase,$nice,$io,$aff,$cache,$aio,$bench,$prod" >> "$CSV"
    echo "$phase nice=$nice io=$io aff=$aff cache=$cache aio=$aio => $bench | prod $prod"
}

main() {
MODE=${1:-$MODE}
start_monitor
if ! wait_vm || ! verify_hostkey; then echo "VM not reachable"; exit 1; fi
if vm_ssh 'pgrep -f Runner.Worker >/dev/null'; then echo "Actions job running; aborting"; exit 1; fi
pause_listener
vm_prepare

if [ "$MODE" = runtime ] || [ "$MODE" = all ]; then
    PID=$(qemu_pid)
    save_threads
    for nice in 19 10 5 0; do
        for io in 7 4 default; do
            apply_threads "$nice" "$io" 0-15
            sleep 2
            IFS=, read -r an ai aa <<< "$(actual_thread)"
            record runtime "$an" "$ai" "$aa" none threads
        done
    done
    for aff in 0-39 0-15; do
        apply_threads 19 7 "$aff"
        sleep 2
        IFS=, read -r an ai aa <<< "$(actual_thread)"
        record affinity "$an" "$ai" "$aa" none threads
    done
    restore_threads
fi

if [ "$MODE" = cache ] || [ "$MODE" = all ]; then
    cp -a "$LAUNCH" "$LAUNCH.perf-backup"
    for combo in none:threads none:native none:io_uring writeback:threads; do
        cache=${combo%%:*}
        aio=${combo##*:}
        STATE=""
        sed -i -E "s/cache=[^, ]*(,aio=[^, ]*)?/cache=$cache,aio=$aio/" "$LAUNCH"
        if ! systemctl restart "$SVC"; then echo "$combo,BOOT_FAIL" >> "$CSV"; continue; fi
        if wait_vm && verify_hostkey; then
            PID=$(qemu_pid)
            save_threads
            apply_threads 19 7 0-15
            actual_opts=$(qemu_opts)
            if ! grep -q "cache=$cache" <<< "$actual_opts" || ! grep -q "aio=$aio" <<< "$actual_opts"; then
                echo "$cache/$aio MISMATCH actual=$actual_opts" >> "$CSV"
                continue
            fi
            vm_prepare
            pause_listener
            sleep 10
            record cache 19 7 0-15 "$cache" "$aio"
        else
            echo "$combo,BOOT_FAIL" >> "$CSV"
        fi
    done
fi

stop_monitor
check_abort
echo "RESULTS: $CSV"
}
if [ "${PERF_TEST_SOURCE:-0}" != 1 ]; then main "$@"; fi

#!/usr/bin/env bash
# Isolated benchmark VM for CodeQL performance. Not registered in GitHub
# Actions. Run as root on technolutions. Restores the normal runner VM on exit.
set -euo pipefail
if [ "${BENCH_TEST_SOURCE:-0}" != 1 ] && [ "$(id -u)" != 0 ]; then echo "root required (sudo)"; exit 1; fi
APP_ID=${APP_ID:-6251607}
INSTALLATION_ID=${INSTALLATION_ID:-193713438}
APP_KEY=${APP_KEY:-/etc/flint-codeql/app.pem}
PYTHON=${PYTHON:-python3}
NS=${NS:-codeql-vm}
BASE=${BASE:-/var/lib/codeql-vm}
IMG=${IMG:-$BASE/base/base.img}
KEY=${KEY:-/home/scr/codeql-vm/vm_key}
WORK=$BASE/bench
CFG=$WORK/config
RUN=$WORK/run
SERIAL=$RUN/serial.log
OUT=${OUT:-/home/scr/codeql-benchmark/perf-results}
mkdir -p "$WORK" "$OUT" "$CFG" "$RUN"
CSV=$OUT/$(date +%Y%m%d-%H%M%S)-benchvm.csv
echo "label,nice,ionice,affinity,cache,aio,cpu_score,cpu_mhz,mem_write_mb_s,seq_read_mb_s,seq_write_mb_s,rand_read_iops,rand_write_iops,rand_read_lat_us,rand_write_lat_us,load1,mem_avail_mb,swap_mb,psi_io,prod_unhealthy" > "$CSV"
DIR=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
PORT=2223
KH=$(mktemp)
QPID=""
MON_PID=""
STOPPED_RUNNER=0
ABORT=$WORK/abort
MON_STOP=$WORK/mon-stop
PROD_LOG=$OUT/prod-$(basename "$CSV")
SSH_OPTS=(-F /dev/null -o BatchMode=yes -o StrictHostKeyChecking=yes -o UserKnownHostsFile="$KH" -o LogLevel=ERROR -o ConnectTimeout=8 -o IdentitiesOnly=yes -i "$KEY" -p "$PORT" vmadmin@127.0.0.1)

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
stop_monitor() { if [ -n "$MON_PID" ]; then touch "$MON_STOP"; wait "$MON_PID" 2>/dev/null || true; MON_PID=""; fi; }
check_abort() { if [ -f "$ABORT" ]; then echo "ABORT: production threshold ($(cat "$ABORT"))"; exit 1; fi; }

vm_ssh() { ip netns exec "$NS" ssh "${SSH_OPTS[@]}" "$@"; }
scan_hostkey() { ip netns exec "$NS" ssh-keyscan -t ed25519 -p "${1:-$PORT}" 127.0.0.1 2>/dev/null; }
verify_hostkey_for() {
    local serial=$1 kh=$2 port=$3 scan fp_scan fp_serial _
    : > "$kh"
    for _ in $(seq 1 60); do
        scan=$(scan_hostkey "$port" 2>/dev/null || true)
        if [ -n "$scan" ]; then
            fp_scan=$(printf '%s\n' "$scan" | ssh-keygen -lf - 2>/dev/null | awk '{print $2}')
            fp_serial=$(grep -aoE 'SHA256:[A-Za-z0-9+/=]+ [^ ]+ \(ED25519\)' "$serial" 2>/dev/null | tail -1 | awk '{print $1}')
            if [ -n "$fp_scan" ] && [ "$fp_serial" = "$fp_scan" ]; then
                printf '%s\n' "$scan" >> "$kh"
                return 0
            fi
        fi
        sleep 10
    done
    return 1
}
verify_hostkey() { verify_hostkey_for "$SERIAL" "$KH" "$PORT"; }
wait_vm() {
    local _
    for _ in $(seq 1 90); do
        if ip netns exec "$NS" ssh -F /dev/null -o BatchMode=yes -o StrictHostKeyChecking=no \
            -o UserKnownHostsFile=/dev/null -o LogLevel=ERROR -o ConnectTimeout=5 \
            -o IdentitiesOnly=yes -i "$KEY" -p "$PORT" vmadmin@127.0.0.1 true 2>/dev/null; then
            return 0
        fi
        sleep 5
    done
    return 1
}
wait_cloud_init() {
    local _
    for _ in $(seq 1 120); do
        if ip netns exec "$NS" ssh -F /dev/null -o BatchMode=yes -o StrictHostKeyChecking=no \
            -o UserKnownHostsFile=/dev/null -o LogLevel=ERROR -o ConnectTimeout=5 \
            -o IdentitiesOnly=yes -i "$KEY" -p "$PORT" vmadmin@127.0.0.1 \
            'test -f /var/lib/cloud/instance-bench-ready' 2>/dev/null; then
            return 0
        fi
        sleep 10
    done
    return 1
}

app_token() {
    local now iat exp header payload sig jwt
    now=$(date +%s); iat=$((now - 60)); exp=$((iat + 540))
    b64() { basenc --base64url | tr -d '=\n'; }
    header=$(printf '{"alg":"RS256","typ":"JWT"}' | b64)
    payload=$(printf '{"iat":%d,"exp":%d,"iss":"%s"}' "$iat" "$exp" "$APP_ID" | b64)
    sig=$(printf '%s.%s' "$header" "$payload" | openssl dgst -sha256 -sign "$APP_KEY" | b64)
    jwt="$header.$payload.$sig"
    curl -fsS -X POST -H "Authorization: Bearer $jwt" -H 'Accept: application/vnd.github+json' \
        "https://api.github.com/app/installations/$INSTALLATION_ID/access_tokens" \
        | "$PYTHON" -c 'import json,sys; print(json.load(sys.stdin)["token"])'
}
normal_vm_busy() {
    # 0 = job running, 1 = idle, 2 = cannot determine
    local token out rc
    token=$(app_token) || return 2
    out=$(curl -fsS -H "Authorization: Bearer $token" -H 'Accept: application/vnd.github+json' \
        https://api.github.com/repos/socir9/Flint/actions/runners) || return 2
    printf '%s' "$out" | "$PYTHON" -c '
import json, sys
runners = [r for r in json.load(sys.stdin)["runners"] if r["status"] == "online"]
if any(r["busy"] for r in runners):
    sys.exit(0)
sys.exit(1 if runners else 2)
'
    rc=$?
    case "$rc" in
        0) return 0 ;;
        1) return 1 ;;
        *) return 2 ;;
    esac
}
require_idle_runner() {
    local rc=0
    normal_vm_busy || rc=$?
    case "$rc" in
        0) echo "an Actions job is running on the normal runner; aborting"; exit 1 ;;
        1) return 0 ;;
        *) echo "cannot determine the normal runner state over SSH; aborting"; exit 1 ;;
    esac
}
cleanup() {
    set +e
    stop_monitor
    if ! stop_vm; then
        echo "bench VM still running; normal runner NOT restored"
        rm -f "$KH"
        return 1
    fi
    rm -f "$RUN/disk.qcow2" "$CFG/seed.iso" "$KH"
    [ "$STOPPED_RUNNER" = 1 ] && systemctl start codeql-vm.service
}
stop_vm() {
    local pid=$QPID state _
    systemctl stop codeql-bench.service 2>/dev/null || true
    for _ in $(seq 1 60); do
        state=$(systemctl is-active codeql-bench.service 2>/dev/null || true)
        if [ "$state" != active ] && [ "$state" != activating ] && { [ -z "$pid" ] || ! kill -0 "$pid" 2>/dev/null; }; then
            QPID=""
            return 0
        fi
        sleep 2
    done
    if [ -n "$pid" ] && kill -0 "$pid" 2>/dev/null; then kill -9 "$pid" 2>/dev/null || true; sleep 2; fi
    if [ -n "$pid" ] && kill -0 "$pid" 2>/dev/null; then
        echo "bench VM could not be stopped (pid $pid)"
        return 1
    fi
    QPID=""
    return 0
}
save_threads() {
    STATE=$(mktemp)
    for t in /proc/"$QPID"/task/*; do tid=${t##*/}; echo "$tid|$(ps -o ni= -p "$tid" | tr -d ' ')|$(taskset -pc "$tid" | awk -F': ' '{print $2}')|$(ionice -p "$tid")" >> "$STATE"; done
}
restore_threads() {
    [ -n "${STATE:-}" ] && [ -f "$STATE" ] || return 0
    [ -n "$QPID" ] && [ -d /proc/"$QPID" ] || { rm -f "$STATE"; STATE=""; return 0; }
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
    rm -f "$STATE"; STATE=""
}
apply_threads() {
    local nice=$1 io=$2 aff=$3 tid
    for t in /proc/"$QPID"/task/*; do
        tid=${t##*/}
        renice -n "$nice" -p "$tid" >/dev/null
        if [ "$io" = default ]; then ionice -c 0 -p "$tid" 2>/dev/null || true; else ionice -c 2 -n "$io" -p "$tid"; fi
        taskset -pc "$aff" "$tid" >/dev/null
    done
}
actual_thread() { local t; t=$(find /proc/"$QPID"/task -mindepth 1 -maxdepth 1 | head -1); t=${t##*/}; echo "$(ps -o ni= -p "$t" | tr -d ' '),$(taskset -pc "$t" | awk -F': ' '{print $2}'),$(ionice -p "$t" | awk '{print $1$3}')"; }

vm_bench() {
    vm_ssh 'bash -s' <<'EOS'
set -euo pipefail
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
cpu=$(openssl speed -seconds 2 -evp sha256 2>/dev/null | tail -1 | awk '{print $NF}')
mhz=$(awk -F: '/MHz/{s+=$2;n++} END{printf "%.0f", s/n}' /proc/cpuinfo)
mem=$(dd if=/dev/zero of=/dev/shm/b bs=1M count=1024 conv=fsync 2>&1 | tail -1 | awk '{printf "%.1f", $1/($(NF-3))/1048576}')
rm -f /dev/shm/b
fio --name=seqwrite --filename="$work/f" --rw=write --bs=1M --size=512M --direct=1 --iodepth=8 --runtime=8 --time_based --output-format=json --output="$work/f2.json" >/dev/null
fio --name=seqread --filename="$work/f" --rw=read --bs=1M --size=512M --direct=1 --iodepth=8 --runtime=8 --time_based --output-format=json --output="$work/f1.json" >/dev/null
fio --name=randread --filename="$work/f" --rw=randread --bs=4k --size=512M --direct=1 --iodepth=32 --runtime=8 --time_based --output-format=json --output="$work/f3.json" >/dev/null
fio --name=randwrite --filename="$work/f" --rw=randwrite --bs=4k --size=512M --direct=1 --iodepth=32 --runtime=8 --time_based --output-format=json --output="$work/f4.json" >/dev/null
echo "$cpu,$mhz,$mem,$(python3 /tmp/fio_parse.py "$work")"
EOS
}

measure() {
    local label=$1 nice=$2 io=$3 aff=$4
    check_abort
    apply_threads "$nice" "$io" "$aff"
    sleep 2
    IFS=, read -r an ai aa <<< "$(actual_thread)"
    local bench prod
    bench=$(vm_bench)
    prod=$(prod_line)
    echo "$label,$an,$ai,$aa,$CUR_CACHE,$CUR_AIO,$bench,$prod" >> "$CSV"
    echo "$label nice=$an io=$ai aff=$aa $CUR_CACHE/$CUR_AIO => $bench | prod $prod"
}

start_vm() {
    local cache=$1 aio=$2
    qemu-img create -f qcow2 -F qcow2 -b "$IMG" "$CFG/disk.tmp" 120G >/dev/null
    rm -f "$RUN/disk.qcow2"
    mv -T "$CFG/disk.tmp" "$RUN/disk.qcow2"
    chown codeqlvm:codeqlvm "$RUN/disk.qcow2"
    rm -f "$SERIAL"
    cloud-localds -N "$CFG/network-config" "$CFG/seed.iso" "$CFG/user-data" "$CFG/meta-data"
    chown codeqlvm:codeqlvm "$CFG/seed.iso"
    local drive_opts="file=$RUN/disk.qcow2,if=virtio,cache=$cache,aio=$aio,discard=unmap"
    systemctl reset-failed codeql-bench.service 2>/dev/null || true
    systemd-run --unit=codeql-bench --service-type=simple --collect \
        -p User=codeqlvm -p Group=codeqlvm -p SupplementaryGroups=kvm \
        -p NetworkNamespacePath=/run/netns/"$NS" \
        -p CPUQuota=1600% -p MemoryMax=44G -p MemorySwapMax=0 \
        -p CPUAffinity=0-15 -p Nice=19 \
        -p IOSchedulingClass=best-effort -p IOSchedulingPriority=7 \
        -p WorkingDirectory="$WORK" \
        /usr/bin/qemu-system-x86_64 \
        -name codeql-bench -machine q35 -enable-kvm -cpu host -smp 16 -m 40960 \
        -drive "$drive_opts" \
        -drive file="$CFG/seed.iso",if=virtio,format=raw,readonly=on \
        -netdev user,id=net0,net=10.0.3.0/24,host=10.0.3.2,dhcpstart=10.0.3.15,hostfwd=tcp:127.0.0.1:$PORT-:22 \
        -device virtio-net-pci,netdev=net0 -display none -serial file:"$SERIAL" -rtc base=utc
    QPID=""
    for _ in $(seq 1 30); do
        QPID=$(systemctl show -p MainPID --value codeql-bench.service 2>/dev/null || echo 0)
        [ "$QPID" -gt 0 ] 2>/dev/null && break
        sleep 1
    done
    [ "$QPID" -gt 0 ] 2>/dev/null || { echo "bench VM failed to start"; systemctl status codeql-bench.service --no-pager 2>&1 | tail -10; return 1; }
    CUR_CACHE=$cache
    CUR_AIO=$aio
    wait_vm || { echo "ERROR: benchmark VM SSH did not become reachable"; tail -20 "$SERIAL"; return 1; }
    wait_cloud_init || { echo "ERROR: cloud-init did not finish in the benchmark VM"; return 1; }
    verify_hostkey || { echo "ERROR: SSH host key fingerprint did not match the serial console"; return 1; }
    vm_ssh 'cat > /tmp/fio_parse.py' < "$DIR/fio_parse.py"
    vm_ssh 'sudo env HTTP_PROXY=http://10.200.0.1:3128 HTTPS_PROXY=http://10.200.0.1:3128 apt-get update -qq && sudo env HTTP_PROXY=http://10.200.0.1:3128 HTTPS_PROXY=http://10.200.0.1:3128 apt-get install -y -qq fio'
}

main() {
trap cleanup EXIT

[ -e "${NETNS_DIR:-/run/netns}/$NS" ] || { echo "missing network namespace $NS"; exit 1; }
[ -f "$IMG" ] || { echo "missing base image $IMG"; exit 1; }
[ -f "$KEY" ] || { echo "missing VM key $KEY"; exit 1; }
for svc in codeql-netns.service codeql-egress.service codeql-guard.service codeql-guard-watch.service codeql-forward-guard.service; do
    systemctl is-active --quiet "$svc" || { echo "$svc is not active"; exit 1; }
done
[ ! -e "$WORK/app.pem" ] || { echo "refusing to run with a GitHub App key in $WORK"; exit 1; }

start_monitor
require_idle_runner
systemctl stop codeql-vm.service
STOPPED_RUNNER=1
admin_key=$(cat /home/scr/codeql-vm/vm_key.pub)
cat > "$CFG/user-data" <<'CLOUD'
#cloud-config
hostname: codeql-bench
manage_resolv_conf: true
resolv_conf:
  nameservers: ['10.200.0.1']
apt:
  http_proxy: http://10.200.0.1:3128
  https_proxy: http://10.200.0.1:3128
packages: [nftables]
users:
  - name: vmadmin
    groups: [sudo]
    shell: /bin/bash
    sudo: ALL=(ALL) NOPASSWD:ALL
    ssh_authorized_keys:
      - __ADMIN_KEY__
bootcmd:
  - mkdir -p /etc/codeql
write_files:
  - path: /etc/nftables.conf
    content: |
      flush ruleset
      table inet guest {
        chain input { type filter hook input priority 0; policy drop;
          iif lo accept; ct state established,related accept; tcp dport 22 accept; icmp type echo-request accept; }
        chain output { type filter hook output priority 0; policy drop;
          oif lo accept; ct state established,related accept;
          ip daddr 10.200.0.1 udp dport 53 accept; ip daddr 10.200.0.1 tcp dport 3128 accept; }
      }
runcmd:
  - nft -f /etc/nftables.conf
  - touch /var/lib/cloud/instance-bench-ready
CLOUD
sed -i "s|__ADMIN_KEY__|$admin_key|" "$CFG/user-data"
printf 'instance-id: codeql-bench-%s\nlocal-hostname: codeql-bench\n' "$(date +%s)" > "$CFG/meta-data"
cat > "$CFG/network-config" <<'NET'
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
chmod 755 "$CFG"
if [ "$(id -u)" = 0 ]; then chown codeqlvm:codeqlvm "$RUN"; fi
chmod 750 "$RUN"

start_vm none threads
save_threads
measure baseline 19 7 0-15
restore_threads
stop_vm
echo "baseline complete; verifying rollback"
systemctl start codeql-vm.service
for _ in $(seq 1 60); do systemctl is-active --quiet codeql-vm.service && break; sleep 2; done
systemctl is-active --quiet codeql-vm.service || { echo "rollback failed: normal runner not active"; exit 1; }
STOPPED_RUNNER=0
echo "rollback verified; continuing with the remaining configurations"
require_idle_runner
systemctl stop codeql-vm.service
STOPPED_RUNNER=1

start_vm none threads
save_threads
measure nice-10 10 7 0-15
measure nice-0 0 7 0-15
measure ionice-4 19 4 0-15
measure ionice-default 19 default 0-15
measure affinity-0-39 19 7 0-39
restore_threads
stop_vm

if start_vm none io_uring; then
    save_threads
    measure aio-io_uring 19 7 0-15
    restore_threads
else
    echo "aio-io_uring,BOOT_FAIL" >> "$CSV"
fi
stop_vm

if start_vm writeback threads; then
    save_threads
    measure cache-writeback 19 7 0-15
    restore_threads
else
    echo "cache-writeback,BOOT_FAIL" >> "$CSV"
fi
stop_vm

stop_monitor
check_abort
echo "RESULTS: $CSV"
}
if [ "${BENCH_TEST_SOURCE:-0}" != 1 ]; then main "$@"; fi

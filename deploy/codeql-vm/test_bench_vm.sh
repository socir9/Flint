#!/usr/bin/env bash
# Mocked tests for bench-vm.sh ordering, rollback and busy detection.
set -u
HERE=$(cd "$(dirname "$0")" && pwd)
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
PASS=0
FAIL=0
check() { if eval "$2"; then echo "PASS: $1"; PASS=$((PASS + 1)); else echo "FAIL: $1"; FAIL=$((FAIL + 1)); fi; }

setup() {
    export BENCH_TEST_SOURCE=1 OUT="$WORK/out" BASE="$WORK/base" NETNS_DIR="$WORK/netns" PYTHON=python
    export IMG="$WORK/base.img" KEY="$WORK/key"
    rm -rf "$WORK/out" "$WORK/base" "$WORK/netns"
    mkdir -p "$OUT" "$BASE" "$NETNS_DIR"
    touch "$NETNS_DIR/codeql-vm" "$IMG" "$KEY"
    LOG="$WORK/log"
    : > "$LOG"
    source "$HERE/bench-vm.sh"
    set +eu +o pipefail
    systemctl() {
        echo "systemctl $*" >> "$LOG"
        case "$*" in
            *"is-active"*"codeql-bench"*) return 3 ;;
            *"is-active"*) return 0 ;;
            *) return 0 ;;
        esac
    }
    start_monitor() { :; }
    stop_monitor() { :; }
}

setup
normal_vm_busy() { return 0; }
stop_vm() { echo "stop_vm" >> "$LOG"; return 0; }
( main ) >/dev/null 2>&1
rc=$?
check "busy runner aborts the run" "[ $rc -ne 0 ]"
check "abort does not start the normal runner" "! grep -q 'start codeql-vm' \"$LOG\""
check "abort still runs cleanup" "grep -q stop_vm \"$LOG\""

setup
STOPPED_RUNNER=1
stop_vm() { return 0; }
cleanup >/dev/null 2>&1
check "rollback restarts the runner this run stopped" "grep -q 'start codeql-vm' \"$LOG\""

setup
STOPPED_RUNNER=0
stop_vm() { return 0; }
cleanup >/dev/null 2>&1
check "rollback leaves an untouched runner alone" "! grep -q 'start codeql-vm' \"$LOG\""

setup
app_token() { echo TOKEN; }
curl() { [ -n "${CURL_BODY:-}" ] || return 22; printf '%s' "$CURL_BODY"; }
CURL_BODY='{"runners":[{"status":"online","busy":true}]}'
rc=0; normal_vm_busy || rc=$?
check "busy -> 0" "[ $rc -eq 0 ]"
CURL_BODY='{"runners":[{"status":"online","busy":false}]}'
rc=0; normal_vm_busy || rc=$?
check "idle -> 1" "[ $rc -eq 1 ]"
CURL_BODY='{"runners":[{"status":"offline","busy":false}]}'
rc=0; normal_vm_busy || rc=$?
check "no online runner -> 2" "[ $rc -eq 2 ]"
CURL_BODY=''
rc=0; normal_vm_busy || rc=$?
check "API failure -> 2" "[ $rc -eq 2 ]"

echo
echo "TOTAL: PASS=$PASS FAIL=$FAIL"
[ "$FAIL" -eq 0 ]

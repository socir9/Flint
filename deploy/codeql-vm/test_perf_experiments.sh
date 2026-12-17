#!/usr/bin/env bash
# shellcheck disable=SC2329,SC1091,SC2034
# Integration tests for perf-experiments.sh using function-level mocks for
# systemctl, SSH, fio/QEMU metrics and thread control. No root required.
set -u
HERE=$(cd "$(dirname "$0")" && pwd)
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
: > "$WORK/results"
PASS=0
FAIL=0
check() {
    if eval "$2"; then echo "PASS: $1"; echo PASS >> "$WORK/results"; else echo "FAIL: $1"; echo FAIL >> "$WORK/results"; fi
}

base_mocks() {
    APPLIED_OPTS=""
    RESTART_COUNT=0
    systemctl() {
        case "$1" in
            show) echo 4242 ;;
            restart)
                RESTART_COUNT=$((RESTART_COUNT + 1))
                echo "RESTART" >> "$CALLS"
                if [ "${FAIL_ON:-0}" = "$RESTART_COUNT" ]; then return 1; fi
                APPLIED_OPTS=$(grep -oE 'cache=[^, ]+|aio=[^, ]+' "$LAUNCH" | paste -sd, -)
                ;;
            *) return 0 ;;
        esac
    }
    qemu_pid() { echo 4242; }
    qemu_opts() { echo "$APPLIED_OPTS"; }
    scan_hostkey() { echo "127.0.0.1 $HK_PUB"; }
    wait_vm() { return 0; }
    vm_ssh() {
        echo "SSH $*" >> "$CALLS"
        case "$*" in
            *Runner.Worker*) return 1 ;;
            *) return 0 ;;
        esac
    }
    vm_prepare() { echo "PREPARE" >> "$CALLS"; }
    vm_bench() { echo "100,2000,500,10,20,30,40,50,60"; }
    prod_line() { echo "${PROD_LINE:-1.0,50000,100,0.0,0}"; }
    actual_thread() { echo "19,0-15,best-effort7"; }
    save_threads() { :; }
    apply_threads() { echo "APPLY $1 $2 $3" >> "$CALLS"; }
    restore_threads() { echo "RESTORE" >> "$CALLS"; }
    pause_listener() { echo "PAUSE" >> "$CALLS"; PAUSED=1; }
    resume_listener() { echo "RESUME" >> "$CALLS"; PAUSED=0; }
}

with_env() {
    local name=$1 body=$2
    (
        export PERF_TEST_SOURCE=1 OUT="$WORK/out-$name" LAUNCH="$WORK/launch-$name.sh" \
            SERIAL="$WORK/serial-$name.log" CALLS="$WORK/calls-$name"
        mkdir -p "$OUT"
        : > "$CALLS"
        printf 'qemu -drive file=x,if=virtio,cache=none,aio=threads,discard=unmap\n' > "$LAUNCH"
        ssh-keygen -q -t ed25519 -N '' -f "$WORK/hk-$name"
        export HK_PUB
        HK_PUB=$(cat "$WORK/hk-$name.pub")
        export HK_FP
        HK_FP=$(ssh-keygen -lf "$WORK/hk-$name.pub" | awk '{print $2}')
        echo "256 $HK_FP root@codeql-runner (ED25519)" > "$SERIAL"
        source "$HERE/perf-experiments.sh"
        set +e +u +o pipefail
        base_mocks
        "$body"
    )
}

test_runtime_matrix_restores_and_resumes() {
    main runtime
    cleanup
    trap - EXIT
    check "runtime writes 14 rows" "[ \$(wc -l < \"\$CSV\") -eq 15 ]"
    check "thread state restored" "grep -q RESTORE \"\$CALLS\""
    check "listener resumed" "grep -q RESUME \"\$CALLS\" && [ \"\${PAUSED:-0}\" = 0 ]"
    check "affinity applied for both sets" "grep -q 'APPLY 19 7 0-39' \"\$CALLS\" && grep -q 'APPLY 19 7 0-15' \"\$CALLS\""
}

test_monitor_aborts_on_unhealthy() {
    PROD_LINE="1.0,50000,100,0.0,1"
    start_monitor
    sleep 6
    stop_monitor
    check "abort file created" "[ -f \"\$ABORT\" ]"
    check "check_abort fails when abort exists" "( check_abort ) >/dev/null 2>&1; [ \$? -ne 0 ]"
}

test_cache_matrix_prepares_and_restores() {
    main cache
    cleanup
    trap - EXIT
    check "cache writes 4 rows" "[ \$(wc -l < \"\$CSV\") -eq 5 ]"
    check "vm_prepare after every reset" "[ \$(grep -c PREPARE \"\$CALLS\") -ge 5 ]"
    check "four restarts" "[ \$RESTART_COUNT -ge 4 ]"
    check "launch restored" "grep -q 'cache=none,aio=threads' \"\$LAUNCH\" && [ ! -f \"\$LAUNCH.perf-backup\" ]"
}

test_cache_restart_failure_is_recorded() {
    FAIL_ON=2
    main cache
    cleanup
    trap - EXIT
    check "boot failure recorded" "grep -q 'BOOT_FAIL' \"\$CSV\""
    check "loop continued after failure" "[ \$(grep -c RESTART \"\$CALLS\") -ge 4 ]"
    check "launch restored after failure" "grep -q 'cache=none,aio=threads' \"\$LAUNCH\""
}

test_hostkey_verification() {
    echo "SHA256:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA root@codeql-runner (ED25519)" > "$SERIAL"
    check "mismatched fingerprint rejected" "! verify_hostkey"
    echo "256 $HK_FP root@codeql-runner (ED25519)" > "$SERIAL"
    check "matching fingerprint accepted" "verify_hostkey"
}

with_env runtime test_runtime_matrix_restores_and_resumes
with_env monitor test_monitor_aborts_on_unhealthy
with_env cache test_cache_matrix_prepares_and_restores
with_env cachefail test_cache_restart_failure_is_recorded
with_env hostkey test_hostkey_verification

echo
PASS=$(grep -c '^PASS$' "$WORK/results" 2>/dev/null || true)
FAIL=$(grep -c '^FAIL$' "$WORK/results" 2>/dev/null || true)
echo "TOTAL: PASS=$PASS FAIL=$FAIL"
[ "$FAIL" -eq 0 ]

#!/bin/sh
set -eu
# Runs only inside the Docker-owned X11 session, with no host display/device mounts.
test -f /run/orbitchat-isolated-display
export ORBITCHAT_TEST_DISPLAY=isolated-x11
export XDG_RUNTIME_DIR="$(mktemp -d /tmp/orbit-runtime.XXXXXX)"
chmod 700 "$XDG_RUNTIME_DIR"
mkdir -p /app/artifacts/system
openbox >/app/artifacts/system/window-manager.log 2>&1 &
wm_pid=$!
if [ "${ORBITCHAT_AUDIO_E2E:-0}" = "1" ]; then
  trap 'kill "$wm_pid" 2>/dev/null || true' EXIT INT TERM
  node scripts/run-audio-e2e.mjs "$@"
  exit
fi
export PULSE_CLIENTCONFIG="$XDG_RUNTIME_DIR/client.conf"
printf 'autospawn=no\n' > "$PULSE_CLIENTCONFIG"
pulseaudio --daemonize=no --exit-idle-time=-1 --log-target=file:/app/artifacts/system/pulse.log &
pulse_pid=$!
ready=0
while ! pactl info >/dev/null 2>&1; do
  ready=$((ready + 1))
  test "$ready" -lt 100 || exit 1
  sleep 0.1
done
pactl load-module module-null-sink sink_name=orbit_output >/dev/null
pactl load-module module-remap-source master=orbit_output.monitor source_name=orbit_microphone >/dev/null
pactl set-default-sink orbit_output
pactl set-default-source orbit_microphone
cleanup() {
  kill "$pulse_pid" 2>/dev/null || true
  wait "$pulse_pid" 2>/dev/null || true
  kill "$wm_pid" 2>/dev/null || true
  case "$XDG_RUNTIME_DIR" in /tmp/orbit-runtime.*) rm -rf -- "$XDG_RUNTIME_DIR" ;; esac
}
trap cleanup EXIT INT TERM
pactl info >/app/artifacts/system/audio.txt
pactl list short sources >>/app/artifacts/system/audio.txt
xdpyinfo >/app/artifacts/system/display.txt
node scripts/package-graphical-smoke.mjs
if [ "${ORBITCHAT_PACKAGE_SMOKE_ONLY:-0}" = "1" ]; then exit 0; fi
node node_modules/@playwright/test/cli.js test --config playwright.visual.config.ts "$@"

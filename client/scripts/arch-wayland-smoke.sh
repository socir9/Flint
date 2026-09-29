#!/bin/bash
set -euo pipefail
test -f /run/orbitchat-isolated-display
export XDG_RUNTIME_DIR
XDG_RUNTIME_DIR=$(mktemp -d)
chmod 700 "$XDG_RUNTIME_DIR"
export XDG_SESSION_TYPE=wayland WLR_BACKENDS=headless WLR_RENDERER=pixman
unset DISPLAY WAYLAND_DISPLAY
printf 'xwayland disable\noutput HEADLESS-1 resolution 1280x800\n' > "$XDG_RUNTIME_DIR/sway.conf"
sway --unsupported-gpu -c "$XDG_RUNTIME_DIR/sway.conf" > "$XDG_RUNTIME_DIR/sway.log" 2>&1 &
compositor=$!
app_pid=
pointer_pid=
portal_pids=()
cleanup() {
  if [[ $? != 0 ]]; then
    tail -30 "$XDG_RUNTIME_DIR/sway.log" >&2
    mkdir -p artifacts/arch/screen-share/diagnostics
    for log in portal-wlr portal pipewire wireplumber; do
      if [[ -f "$XDG_RUNTIME_DIR/$log.log" ]]; then cp "$XDG_RUNTIME_DIR/$log.log" artifacts/arch/screen-share/diagnostics/; fi
    done
    if [[ -f "$XDG_RUNTIME_DIR/application.log" ]]; then cp "$XDG_RUNTIME_DIR/application.log" /tmp/orbitchat-wayland-failure.log; fi
  fi
  if test -n "$app_pid"; then kill "$app_pid" 2>/dev/null || true; fi
  if test -n "$pointer_pid"; then kill "$pointer_pid" 2>/dev/null || true; fi
  for pid in "${portal_pids[@]}"; do kill "$pid" 2>/dev/null || true; done
  kill "$compositor" 2>/dev/null || true
  wait "$compositor" 2>/dev/null || true
  rm -rf "$XDG_RUNTIME_DIR"
}
trap cleanup EXIT
for ((i=0;i<100;i++)); do
  sockets=("$XDG_RUNTIME_DIR"/sway-ipc.*.sock)
  test -S "${sockets[0]}" && break
  sleep .1
done
export SWAYSOCK="${sockets[0]}"
wayland_sockets=("$XDG_RUNTIME_DIR"/wayland-*)
WAYLAND_DISPLAY="$(basename "${wayland_sockets[0]}")"
export WAYLAND_DISPLAY
test -S "$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY"
export ORBITCHAT_TEST_DISPLAY=isolated-wayland ORBITCHAT_PACKAGE_INPUT=1
export ORBITCHAT_TEST_USER_DATA="$XDG_RUNTIME_DIR/profile"
mkfifo "$XDG_RUNTIME_DIR/pointer"
python scripts/wayland-pointer.py < "$XDG_RUNTIME_DIR/pointer" &
pointer_pid=$!
exec 3> "$XDG_RUNTIME_DIR/pointer"

if [[ "${1:-}" == --screen-share ]]; then
  export XDG_CURRENT_DESKTOP=sway
  mkdir -p "$XDG_RUNTIME_DIR/config/xdg-desktop-portal-wlr"
  export XDG_CONFIG_HOME="$XDG_RUNTIME_DIR/config"
  printf '[screencast]\nchooser_type=simple\nchooser_cmd=slurp -f %%o -or\n' > "$XDG_CONFIG_HOME/xdg-desktop-portal-wlr/config"
  dbus-update-activation-environment WAYLAND_DISPLAY XDG_CURRENT_DESKTOP XDG_CONFIG_HOME XDG_RUNTIME_DIR
  if [[ "${ORBITCHAT_PORTAL_FAILURE:-}" != pipewire ]]; then
    pipewire > "$XDG_RUNTIME_DIR/pipewire.log" 2>&1 & portal_pids+=($!)
  fi
  wireplumber > "$XDG_RUNTIME_DIR/wireplumber.log" 2>&1 & portal_pids+=($!)
  if [[ "${ORBITCHAT_PORTAL_FAILURE:-}" == backend ]]; then
    mkdir -p "$XDG_CONFIG_HOME/xdg-desktop-portal"
    printf '[preferred]\ndefault=none;\n' > "$XDG_CONFIG_HOME/xdg-desktop-portal/portals.conf"
  else
    if [[ "${ORBITCHAT_PORTAL_FAILURE:-}" == denied ]]; then
      printf '[screencast]\nchooser_type=simple\nchooser_cmd=/bin/false\n' > "$XDG_CONFIG_HOME/xdg-desktop-portal-wlr/config"
    fi
    /usr/lib/xdg-desktop-portal-wlr > "$XDG_RUNTIME_DIR/portal-wlr.log" 2>&1 & portal_pids+=($!)
  fi
  /usr/lib/xdg-desktop-portal > "$XDG_RUNTIME_DIR/portal.log" 2>&1 & portal_pids+=($!)
  sleep 2
  node scripts/wayland-screen-share.mjs
  exit
fi
WAYLAND_DEBUG=client orbitchat > "$XDG_RUNTIME_DIR/application.log" 2>&1 &
app_pid=$!
for ((i=0;i<300;i++)); do
  if grep -q 'ORBITCHAT_PACKAGE_INPUT_READY ' "$XDG_RUNTIME_DIR/application.log" && grep -q '"formReady":true' "$XDG_RUNTIME_DIR/application.log"; then break; fi
  kill -0 "$app_pid"
  sleep .1
done
node scripts/verify-wayland-smoke.mjs "$XDG_RUNTIME_DIR/application.log" artifacts/arch
swaymsg -t get_tree > artifacts/arch/wayland-tree.json
node -e 'const fs=require("fs");const tree=JSON.parse(fs.readFileSync("artifacts/arch/wayland-tree.json"));function walk(n){return [n,...(n.nodes||[]).flatMap(walk),...(n.floating_nodes||[]).flatMap(walk)]}const win=walk(tree).find(n=>n.pid===Number(process.argv[1]));if(!win||win.shell!=="xdg_shell")process.exit(1)' "$app_pid"
swaymsg "[pid=$app_pid] floating enable, resize set 1000 700, move position 140 38, focus"
sleep 3
# Coordinates refer to the fixed 1280x800 output and 1000x700 app window.
# Exercise Chromium's required-field validation popover using the actual pointer.
printf '850 600\n' >&3
sleep 1
grim artifacts/arch/wayland-dialog.png
grep -q '"validation":true' "$XDG_RUNTIME_DIR/application.log"
printf '800 440\n' >&3
sleep .5
wtype -s 500 -d 50 'orbit-wayland-keyboard' -s 500
sleep 1
grep -q '"keyboard":true' "$XDG_RUNTIME_DIR/application.log"
grim artifacts/arch/wayland-input.png
printf '970 200\n' >&3
sleep 1
grim artifacts/arch/wayland-mouse.png
grep -q '"mouse":true' "$XDG_RUNTIME_DIR/application.log"
swaymsg -t get_tree > artifacts/arch/wayland-resized-tree.json
node -e 'const fs=require("fs");const tree=JSON.parse(fs.readFileSync("artifacts/arch/wayland-resized-tree.json"));function walk(n){return [n,...(n.nodes||[]).flatMap(walk),...(n.floating_nodes||[]).flatMap(walk)]}const win=walk(tree).find(n=>n.pid===Number(process.argv[1]));if(!win||win.rect.width!==1000||win.rect.height+win.deco_rect.height!==700)process.exit(1)' "$app_pid"
grep 'ORBITCHAT_INPUT_STATE ' "$XDG_RUNTIME_DIR/application.log" > artifacts/arch/input-state.txt
swaymsg "[pid=$app_pid] kill"
wait "$app_pid"
app_pid=
printf 'NATIVE WAYLAND; XWayland disabled; normal launcher; compositor close exit 0\n' > artifacts/arch/wayland.txt

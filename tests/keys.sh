#!/bin/sh
# The suite's standard keys in the launcher views under Xvfb: F1 and `?`
# open the help layer and Escape closes it before the window, `?` is text
# once something is typed, Ctrl+Q and Ctrl+W quit (also NIRUPANEL).
#
# Usage: keys.sh /path/to/nirulauncher [DISPLAY_NUMBER]
# Its own process group: whatever it starts ends with it (tests/pgroup.sh).
# shellcheck disable=SC1091
. "$(dirname "$0")/pgroup.sh"
set -eu
# F1 through XTest: older xdotool sends `key F1` as Alt+F1 (tests/presskey.py).
presskey() { python3 -I "$(dirname "$0")/presskey.py" "$@"; }
BIN=${1:?usage: keys.sh BIN [DISPLAY_NUMBER]}
BIN=$(CDPATH='' cd -- "$(dirname "$BIN")" && pwd)/$(basename "$BIN")
N=${2:-${XVFB_DISPLAY:-94}}
T=$(mktemp -d)
XVFB_PID=""
PID=""
cleanup() {
  [ -z "$PID" ] || kill "$PID" 2>/dev/null || :
  [ -z "$XVFB_PID" ] || kill "$XVFB_PID" 2>/dev/null || :
  rm -rf "$T"
}
trap cleanup EXIT INT TERM
fail() { echo "FAIL $*"; [ ! -s "$T/err" ] || cat "$T/err"; exit 1; }
mkdir -p "$T/home" "$T/data/applications" "$T/bin"
printf '[Desktop Entry]\nType=Application\nName=Keys fixture\nExec=true\n' \
  > "$T/data/applications/keys.desktop"
# Providers answer at once and do nothing.
for name in niructl nirux niruclip nirushare tailscale wpctl xrandr nirunotify; do
  printf '#!/bin/sh\nexit 0\n' > "$T/bin/$name"; chmod +x "$T/bin/$name"
done
Xvfb ":$N" -screen 0 1920x1080x24 -nolisten tcp -noreset >"$T/xvfb.log" 2>&1 &
XVFB_PID=$!
i=0
while [ ! -S "/tmp/.X11-unix/X$N" ]; do
  i=$((i + 1)); [ "$i" -gt 100 ] && { cat "$T/xvfb.log"; exit 1; }
  sleep 0.05
done
export DISPLAY=":$N" HOME="$T/home" XDG_CONFIG_HOME="$T/home/.config" \
  XDG_DATA_HOME="$T/data" XDG_STATE_HOME="$T/home/.state" \
  XDG_CACHE_HOME="$T/home/.cache" NIRU_UI_SCALE=1 PATH="$T/bin:$PATH"

start() {
  "$BIN" "$@" > "$T/out" 2>"$T/err" &
  PID=$!
  i=0
  while [ -z "$(xdotool search --pid "$PID" 2>/dev/null | head -1)" ]; do
    i=$((i + 1)); [ "$i" -gt 200 ] && fail "no window for $*"
    kill -0 "$PID" 2>/dev/null || fail "$* exited early"
    sleep 0.02
  done
  sleep 0.2
}
alive() { kill -0 "$PID" 2>/dev/null; }
closed() { # NAME
  i=0
  while alive; do
    i=$((i + 1)); [ "$i" -gt 100 ] && fail "$1: the window did not close"
    sleep 0.02
  done
  wait "$PID" 2>/dev/null || :
  PID=""
  echo "PASS $1"
}

start --apps
presskey F1; sleep 0.15
xdotool key Escape; sleep 0.2
alive || fail 'Escape on the help layer closed the launcher'
xdotool key question; sleep 0.15
xdotool key Escape; sleep 0.2
alive || fail 'Escape after ? closed the launcher'
xdotool key Escape
closed 'F1 and ? open help in the Apps view; Escape closes it first, then the window'

start --apps
xdotool type --delay 10 'keys?'
xdotool key Escape
closed '? is text once something is typed (Escape then closes at once)'

start --apps
xdotool key ctrl+q
closed 'Ctrl+Q quits the Apps view'

start --settings
xdotool key ctrl+w
closed 'Ctrl+W quits the Settings view'

start --apps
presskey F1; sleep 0.15
xdotool key ctrl+q
closed 'Ctrl+Q quits from the help layer'

start --note
xdotool type --delay 10 '?'
sleep 0.15
xdotool key Escape
closed 'In the quick note ? is text, not help'

start --panel
xdotool key ctrl+q
closed 'Ctrl+Q quits NIRUPANEL'

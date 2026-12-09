#!/bin/sh
# The Modes view and the Layouts row against a real NIRUWM (0.43 or later)
# in a private Xvfb: `niructl mode list --json` and `niructl layouts --json`
# have the shape NIRULAUNCHER reads, every mode of the list can be turned on
# from the Modes view through the real niructl (`niructl subscribe` reports
# it), a timer row gives the mode `--minutes`, Enter on the active mode ends
# it, and NIRU Actions' Layouts row starts NIRULAYOUT.
#
# Usage: tests/real-niruwm.sh BIN [NIRUWM_RELEASE_DIR]
#        (or NIRUWM_DIR=...; XVFB_DISPLAY=N chooses the display, default 99)
# NIRUWM_RELEASE_DIR holds niruwm and niructl (target/release of a NIRUWM
# checkout). Without it the test is skipped: CI has no NIRUWM build.
#
# The window manager runs with its own HOME, configuration and runtime
# folder, PATH holds only this test's folder and the system's own tools,
# the session and system buses are switched off and the programs a mode
# would change the machine with (power profile, PipeWire, notifications)
# are stand-ins that only record their arguments.
# Its own process group: whatever it starts ends with it (tests/pgroup.sh).
# shellcheck disable=SC1091
. "$(dirname "$0")/pgroup.sh"
set -eu
BIN=${1:?usage: real-niruwm.sh BIN [NIRUWM_RELEASE_DIR]}
BIN=$(CDPATH='' cd -- "$(dirname "$BIN")" && pwd)/$(basename "$BIN")
WM=${2:-${NIRUWM_DIR:-}}
if [ -z "$WM" ]; then
  echo "SKIP real-niruwm: no NIRUWM release dir given"
  exit 0
fi
WM=$(CDPATH='' cd -- "$WM" && pwd)
[ -x "$WM/niruwm" ] && [ -x "$WM/niructl" ] || { echo "FAIL no niruwm and niructl in $WM"; exit 1; }
N=${XVFB_DISPLAY:-99}
T=$(mktemp -d)
PIDS=""
LAUNCHER=""
cleanup() {
  [ -z "$LAUNCHER" ] || kill "$LAUNCHER" 2>/dev/null || :
  for p in $PIDS; do kill "$p" 2>/dev/null || :; done
  sleep 0.2
  rm -rf "$T"
}
trap cleanup EXIT INT TERM
fail() {
  echo "FAIL $*"
  echo "--- launcher"; cat "$T/err" 2>/dev/null || :
  echo "--- niruwm"; tail -n 20 "$T/wm.log" 2>/dev/null || :
  echo "--- mode events"; tail -n 5 "$T/events" 2>/dev/null || :
  exit 1
}
ok() { echo "PASS $*"; }
wait_for() { # CONDITION SECONDS
  i=0
  while [ "$i" -lt $(($2 * 20)) ]; do
    if eval "$1"; then return 0; fi
    sleep 0.05
    i=$((i + 1))
  done
  return 1
}

mkdir -p "$T/home" "$T/config/niruwm" "$T/state" "$T/cache" "$T/data/applications" "$T/bin"
mkdir -m 700 "$T/run"
ln -s "$WM/niruwm" "$WM/niructl" "$T/bin/"
for tool in powerprofilesctl pw-metadata wpctl pactl dunstctl makoctl notify-send \
  systemctl pkexec sudo brightnessctl gammastep nirux niruio nirulayout; do
  printf '#!/bin/sh\nprintf "%%s %%s\\n" %s "$*" >> "%s/calls"\n' "$tool" "$T" > "$T/bin/$tool"
  chmod +x "$T/bin/$tool"
done
export DISPLAY=":$N" HOME="$T/home" XDG_CONFIG_HOME="$T/config" XDG_STATE_HOME="$T/state" \
  XDG_CACHE_HOME="$T/cache" XDG_DATA_HOME="$T/data" XDG_RUNTIME_DIR="$T/run" \
  DBUS_SESSION_BUS_ADDRESS=disabled: DBUS_SYSTEM_BUS_ADDRESS="unix:path=$T/no-bus" \
  PATH="$T/bin:/usr/bin:/bin" NIRU_UI_SCALE=1
Xvfb ":$N" -screen 0 1600x900x24 -nolisten tcp -noreset >"$T/xvfb.log" 2>&1 &
PIDS="$PIDS $!"
wait_for 'xprop -root >/dev/null 2>&1' 5 || fail "Xvfb :$N did not start"
niruwm >"$T/wm.log" 2>&1 &
PIDS="$PIDS $!"
wait_for 'xprop -root _NIRUWM_MONITORS 2>/dev/null | grep -q "\""' 10 || fail "NIRUWM did not start"
ok "NIRUWM $(niructl status 2>/dev/null | head -n 1 || :) runs in :$N"

# The contracts NIRULAUNCHER reads.
niructl mode list --json > "$T/modes.json" || fail "niructl mode list --json failed"
python3 - "$T/modes.json" <<'PY' || fail "mode list: $(cat "$T/modes.json")"
import json, sys
modes = json.load(open(sys.argv[1]))
names = [m["name"] for m in modes]
assert set(names) >= {"normal", "focus", "meeting", "present", "studio", "game"}, names
for m in modes:
    for k in ("label", "icon", "description"):
        assert isinstance(m[k], str), (m, k)
    assert isinstance(m["active"], bool) and isinstance(m["takes_minutes"], bool), m
assert [m["name"] for m in modes if m["active"]] == ["normal"], modes
PY
ok "niructl mode list --json: $(python3 -c 'import json,sys; print(" ".join(m["name"] for m in json.load(open(sys.argv[1]))))' "$T/modes.json")"
niructl layouts --json > "$T/layouts.json" || fail "niructl layouts --json failed"
python3 - "$T/layouts.json" <<'PY' || fail "layouts: $(cat "$T/layouts.json")"
import json, sys
layouts = json.load(open(sys.argv[1]))
names = [l["name"] for l in layouts]
assert {"tile", "monocle", "scroll"} <= set(names), names
assert all(isinstance(l["label"], str) and l["label"] for l in layouts), layouts
PY
ok "niructl layouts --json: $(python3 -c 'import json,sys; print(len(json.load(open(sys.argv[1]))))' "$T/layouts.json") layouts"

niructl subscribe --events mode > "$T/events" 2>&1 &
PIDS="$PIDS $!"
wait_for 'grep -q "\"hello\"" "$T/events"' 5 || fail "no hello from niructl subscribe"
active() {
  grep '"event":"mode"' "$T/events" | tail -n 1 | sed -n 's/.*"active":"\([^"]*\)".*/\1/p'
}

open_view() {
  : > "$T/err"
  "$BIN" "$@" >"$T/out" 2>"$T/err" &
  LAUNCHER=$!
  wait_for 'xdotool search --name "^NIRULANCHER$" >/dev/null 2>&1' 5 || fail "$*: no window"
  sleep 0.4
}
closed() {
  wait_for '! kill -0 "$LAUNCHER" 2>/dev/null' 3 || fail "$1: still open"
  wait "$LAUNCHER" 2>/dev/null || :
  LAUNCHER=""
}
query() {
  xdotool key --repeat 40 --delay 2 BackSpace
  xdotool type --delay 15 "$1"
  sleep 0.2
}

# Every mode of the real list from the Modes view, by its label.
open_view --modes
grep -q 'not available' "$T/err" && fail "the Modes view says modes are not available"
for name in focus meeting present studio game; do
  label=$(python3 -c 'import json,sys; print([m["label"] for m in json.load(open(sys.argv[1])) if m["name"] == sys.argv[2]][0])' "$T/modes.json" "$name")
  query "$label"
  xdotool key Return
  wait_for '[ "$(active)" = "$name" ]' 5 || fail "Enter on $label: NIRUWM says $(active)"
  kill -0 "$LAUNCHER" 2>/dev/null || fail "the Modes view closed after $label"
done
ok "the Modes view turns on focus, meeting, present, studio and game"
niructl mode status --json | grep -q '"game"' || fail "mode status: $(niructl mode status --json)"
# Enter on the active mode ends it.
query Game
xdotool key Return
wait_for '[ "$(active)" = normal ]' 5 || fail "Enter on the active Game: NIRUWM says $(active)"
ok "Enter on the active mode ends it (niructl mode clear)"
# A timer row: 25 minutes, then Focus takes them.
query 'Focus timer'
xdotool key Return
sleep 0.3
query Focus
xdotool key Return
wait_for '[ "$(active)" = focus ]' 5 || fail "Focus with a timer: NIRUWM says $(active)"
grep '"event":"mode"' "$T/events" | tail -n 1 | grep -q '"until":[0-9]' \
  || fail "Focus has no time limit: $(tail -n 1 "$T/events")"
ok "a timer row sets the minutes (until $(tail -n 1 "$T/events" | sed -n 's/.*"until":\([0-9]*\).*/\1/p'))"
query Normal
xdotool key Return
wait_for '[ "$(active)" = normal ]' 5 || fail "Enter on Normal: NIRUWM says $(active)"
xdotool key Escape
closed "Modes Escape"
ok "Normal ends the mode; Escape closes"

# NIRU Actions: the Modes and Layouts rows; Layouts starts NIRULAYOUT.
"$BIN" --list-actions > "$T/actions"
grep -q 'action:modes$' "$T/actions" || fail "no Modes row in NIRU Actions"
grep -q 'action:layouts$' "$T/actions" || fail "no Layouts row in NIRU Actions"
: > "$T/calls"
open_view --actions
query Layouts
xdotool key Return
wait_for 'grep -q "^nirulayout" "$T/calls"' 5 || fail "Layouts did not start nirulayout: $(cat "$T/calls")"
closed "Layouts"
ok "NIRU Actions' Layouts row starts nirulayout"

# The older mode commands the Actions rows still run.
niructl mode focus 60 >/dev/null || fail "niructl mode focus 60 failed"
wait_for '[ "$(active)" = focus ]' 5 || fail "mode focus 60: NIRUWM says $(active)"
niructl mode presentation 60 >/dev/null || fail "niructl mode presentation 60 failed"
wait_for '[ "$(active)" = present ]' 5 || fail "mode presentation 60: NIRUWM says $(active)"
niructl mode stop >/dev/null || fail "niructl mode stop failed"
wait_for '[ "$(active)" = normal ]' 5 || fail "mode stop: NIRUWM says $(active)"
ok "niructl mode focus|presentation 60 and mode stop (the Actions rows)"
echo "PASS real-niruwm"

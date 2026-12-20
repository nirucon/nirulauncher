#!/bin/sh
# LocalSend rows of the Share view (NIRU Share 0.5), under Xvfb.
#
# 1. A fake nirushare reports LocalSend on and a phone nearby. The Share
#    view lists "Share clipboard with Pixel 9" (LocalSend); Enter sends the
#    clipboard to the phone by its fingerprint. Opening the view asks the
#    service to announce itself.
# 2. With LocalSend off, the toggle row turns it on.
# 3. An older nirushare without `localsend`: no LocalSend rows.
#
# SHOTS=DIR saves screenshots of the view there.
# Usage: share-localsend.sh /path/to/nirulauncher
# Its own process group: whatever it starts ends with it (tests/pgroup.sh).
# shellcheck disable=SC1091
. "$(dirname "$0")/pgroup.sh"
set -eu
BIN=${1:?usage: share-localsend.sh BIN}
BIN=$(CDPATH='' cd -- "$(dirname "$BIN")" && pwd)/$(basename "$BIN")
T=$(mktemp -d)
XVFB_PID=""
cleanup() {
  pkill -f "^$BIN" 2>/dev/null || :
  [ -z "$XVFB_PID" ] || kill "$XVFB_PID" 2>/dev/null || :
  rm -rf "$T"
}
trap cleanup EXIT INT TERM
fail() { echo "FAIL $*"; [ ! -s "$T/err" ] || cat "$T/err"; exit 1; }

mkdir -p "$T/bin" "$T/home" "$T/state"
cat > "$T/bin/nirushare" <<'FAKE'
#!/bin/sh
case "$*" in
  "localsend status --json")
    [ -z "${OLD_NIRUSHARE:-}" ] || { echo 'nirushare: unknown command: localsend' >&2; exit 1; }
    echo "{\"enabled\":${LS_ON:-true},\"state\":\"on\",\"alias\":\"othala\",\"folder\":\"/home/u/Downloads\"}" ;;
  "localsend devices --json")
    echo '[{"alias":"Pixel 9","fingerprint":"0A1B2C3D","model":"Google","kind":"mobile","known":true}]' ;;
  "devices") echo '[]' ;;
  "inbox") echo '[{"id":"1-a","kind":"files","name":"3 files","sender":"Pixel 9","via":"localsend","received":1,"path":"/tmp","text":"","read":false}]' ;;
  "discord list --json") echo '[]' ;;
  *) printf '%s\n' "nirushare $*" >> "$LOG" ;;
esac
FAKE
chmod +x "$T/bin/nirushare"

Xvfb ":${XVFB_DISPLAY:-96}" -screen 0 1280x800x24 -nolisten tcp -noreset >"$T/xvfb.log" 2>&1 &
XVFB_PID=$!
i=0
while [ ! -S /tmp/.X11-unix/X${XVFB_DISPLAY:-96} ]; do
  i=$((i + 1)); [ "$i" -gt 100 ] && { cat "$T/xvfb.log"; exit 1; }
  sleep 0.05
done
export DISPLAY=":${XVFB_DISPLAY:-96}" HOME="$T/home" XDG_CONFIG_HOME="$T/home/.config" \
  XDG_DATA_HOME="$T/data" XDG_STATE_HOME="$T/state" LOG="$T/log" \
  PATH="$T/bin:$PATH"
: > "$LOG"

window() { xdotool search --name '^NIRULANCHER$' 2>/dev/null | head -1; }
open() {
  "$BIN" "$@" >"$T/out" 2>"$T/err" &
  i=0
  while [ -z "$(window)" ]; do
    i=$((i + 1)); [ "$i" -gt 100 ] && fail "$*: no window"
    sleep 0.05
  done
  sleep 0.3
}
closed() {
  i=0
  while [ -n "$(window)" ]; do
    i=$((i + 1)); [ "$i" -gt 100 ] && fail "$1: window stayed open"
    sleep 0.05
  done
}
logged() {
  i=0
  while ! grep -qxF -- "$1" "$LOG"; do
    i=$((i + 1)); [ "$i" -gt 60 ] && fail "$2: log is '$(cat "$LOG")'"
    sleep 0.05
  done
}
shot() { [ -z "${SHOTS:-}" ] || import -window root "$SHOTS/$1.png"; }

open --share
sleep 1.2
shot share
logged "nirushare localsend announce" 'announce on open'
xdotool type --delay 20 'share clipboard with pixel'
sleep 0.4
shot pixel
xdotool key Return
closed 'send to pixel'
logged "nirushare localsend send --to 0A1B2C3D --clipboard" 'send to pixel'
echo 'PASS Share clipboard with Pixel 9 (LocalSend) sends by fingerprint'

: > "$LOG"
LS_ON=false open --share
sleep 1.2
xdotool type --delay 20 'receive with localsend'
sleep 0.4
xdotool key Return
closed 'turn on'
logged "nirushare localsend on" 'turn on'
grep -qxF "nirushare localsend announce" "$LOG" && fail 'announced while off'
echo 'PASS Receive with LocalSend turns it on'

: > "$LOG"
OLD_NIRUSHARE=1 open --share
sleep 1.2
xdotool type --delay 20 'localsend'
sleep 0.4
shot old
xdotool key Return
sleep 0.5
grep -q localsend "$LOG" && fail "an older nirushare got: $(cat "$LOG")"
echo 'PASS an older nirushare: no LocalSend rows'

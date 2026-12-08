#!/bin/sh
# First-frame benchmark under a private Xvfb: start to the first frame drawn
# (DAMAGE on the new window, examples/first_frame.rs), median of RUNS
# interleaved runs, for the Apps view and `--dmenu` with 10 lines, 100 000
# lines from a file and 100 000 lines streamed through a pipe. With 100 000
# lines it also times the frame that answers one typed letter (a full
# search). BASE, when given, is an older binary timed on its Apps view in
# the same interleaving.
#
# Usage: first-frame.sh BIN FIRST_FRAME_TOOL [BASE] [DISPLAY_NUMBER]
# Its own process group: whatever it starts ends with it (tests/pgroup.sh).
# shellcheck disable=SC1091
. "$(dirname "$0")/pgroup.sh"
set -eu
BIN=$(CDPATH='' cd -- "$(dirname "$1")" && pwd)/$(basename "$1")
TOOL=$(CDPATH='' cd -- "$(dirname "$2")" && pwd)/$(basename "$2")
BASE=${3:-}
N=${4:-${XVFB_DISPLAY:-96}}
RUNS=${RUNS:-30}
T=$(mktemp -d)
XVFB_PID=""
cleanup() { [ -z "$XVFB_PID" ] || kill "$XVFB_PID" 2>/dev/null || :; rm -rf "$T"; }
trap cleanup EXIT INT TERM
mkdir -p "$T/home" "$T/data/applications"
printf '[Desktop Entry]\nType=Application\nName=Bench fixture\nExec=true\n' \
  > "$T/data/applications/bench.desktop"
seq 1 10 | sed 's/^/menu entry /' > "$T/ten"
seq 1 100000 | sed 's/^/line /; s/$/ of the benchmark input/' > "$T/big"
Xvfb ":$N" -screen 0 1280x800x24 -nolisten tcp -noreset >"$T/xvfb.log" 2>&1 &
XVFB_PID=$!
i=0
while [ ! -S "/tmp/.X11-unix/X$N" ]; do
  i=$((i + 1)); [ "$i" -gt 100 ] && { cat "$T/xvfb.log"; exit 1; }
  sleep 0.05
done
export DISPLAY=":$N" HOME="$T/home" XDG_CONFIG_HOME="$T/home/.config" \
  XDG_DATA_HOME="$T/data" XDG_STATE_HOME="$T/home/.state" XDG_CACHE_HOME="$T/home/.cache" \
  NIRU_UI_SCALE=1
# One warm-up each: the fc-match answer is cached after the first start.
"$TOOL" -- "$BIN" --apps >/dev/null
[ -z "$BASE" ] || "$TOOL" -- "$BASE" --apps >/dev/null
run=0
while [ "$run" -lt "$RUNS" ]; do
  [ -z "$BASE" ] || "$TOOL" -- "$BASE" --apps >> "$T/base-apps"
  "$TOOL" -- "$BIN" --apps >> "$T/apps"
  "$TOOL" --stdin "$T/ten" -- "$BIN" --dmenu >> "$T/dmenu-10"
  "$TOOL" --stdin "$T/big" -- "$BIN" --dmenu >> "$T/dmenu-100k-file"
  "$TOOL" --stream 100000 -- "$BIN" --dmenu >> "$T/dmenu-100k-pipe"
  run=$((run + 1))
done
run=0
while [ "$run" -lt "${KEY_RUNS:-5}" ]; do
  "$TOOL" --stdin "$T/big" --key 0x37 -- "$BIN" --dmenu >> "$T/dmenu-100k-key"
  run=$((run + 1))
done
median() { awk "{print \$$2}" "$1" | sort -n | awk '{a[NR]=$1} END {m=(NR%2)?a[(NR+1)/2]:(a[NR/2]+a[NR/2+1])/2; printf "%.2f ms (min %.2f, max %.2f, n=%d)", m, a[1], a[NR], NR}'; }
[ -z "$BASE" ] || echo "base --apps:              $(median "$T/base-apps" 1)"
echo "--apps:                   $(median "$T/apps" 1)"
echo "--dmenu, 10 lines:        $(median "$T/dmenu-10" 1)"
echo "--dmenu, 100k file:       $(median "$T/dmenu-100k-file" 1)"
echo "--dmenu, 100k pipe:       $(median "$T/dmenu-100k-pipe" 1)"
echo "--dmenu, 100k, key to frame: $(median "$T/dmenu-100k-key" 2)"

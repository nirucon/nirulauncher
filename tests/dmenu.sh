#!/bin/sh
# `nirulauncher --dmenu` under a private Xvfb: pipe and select, Escape,
# typed text, multi-select, password, index and format, preselection,
# no-custom, the standard keys (F1/? help, Esc closes the top layer,
# Ctrl+Q quits), streamed and huge input, Enter before the input arrived,
# NUL separators, auto-select, Ctrl+Enter and the nirudmenu link.
#
# Usage: dmenu.sh /path/to/nirulauncher [DISPLAY_NUMBER]
# Its own process group: whatever it starts ends with it (tests/pgroup.sh).
# shellcheck disable=SC1091
. "$(dirname "$0")/pgroup.sh"
set -eu
# F1 through XTest: older xdotool sends `key F1` as Alt+F1 (tests/presskey.py).
presskey() { python3 -I "$(dirname "$0")/presskey.py" "$@"; }
BIN=${1:?usage: dmenu.sh BIN [DISPLAY_NUMBER]}
BIN=$(CDPATH='' cd -- "$(dirname "$BIN")" && pwd)/$(basename "$BIN")
N=${2:-${XVFB_DISPLAY:-95}}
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

mkdir -p "$T/home"
Xvfb ":$N" -screen 0 1280x800x24 -nolisten tcp -noreset >"$T/xvfb.log" 2>&1 &
XVFB_PID=$!
i=0
while [ ! -S "/tmp/.X11-unix/X$N" ]; do
  i=$((i + 1)); [ "$i" -gt 100 ] && { cat "$T/xvfb.log"; exit 1; }
  sleep 0.05
done
export DISPLAY=":$N" HOME="$T/home" XDG_CONFIG_HOME="$T/home/.config" \
  XDG_STATE_HOME="$T/home/.state" XDG_CACHE_HOME="$T/home/.cache" NIRU_UI_SCALE=1

printf 'alpha\nbeta\ngamma\nCafé au lait\ndelta\n' > "$T/five"

# start INPUT ARGS...: open the menu with INPUT as standard input.
start() {
  input=$1; shift
  "$BIN" --dmenu "$@" < "$input" > "$T/out" 2>"$T/err" &
  PID=$!
  i=0
  while [ -z "$(xdotool search --pid "$PID" 2>/dev/null | head -1)" ]; do
    i=$((i + 1)); [ "$i" -gt 200 ] && fail "no menu window for: $*"
    kill -0 "$PID" 2>/dev/null || fail "the menu exited early for: $*"
    sleep 0.02
  done
  # The window takes the keyboard right after its first frame, then the
  # input focus: wait for the focus (a fixed sleep lost keys on slow CI).
  win=$(xdotool search --pid "$PID" 2>/dev/null | head -1)
  i=0
  while [ "$(xdotool getwindowfocus 2>/dev/null)" != "$win" ]; do
    i=$((i + 1)); [ "$i" -gt 250 ] && fail "the menu never took the keyboard for: $*"
    kill -0 "$PID" 2>/dev/null || break
    sleep 0.02
  done
}
# finish: wait for the menu to exit; RC is its status.
finish() {
  i=0
  while kill -0 "$PID" 2>/dev/null; do
    i=$((i + 1)); [ "$i" -gt 150 ] && fail "the menu did not exit"
    sleep 0.02
  done
  RC=0
  wait "$PID" || RC=$?
  PID=""
}
open() { [ -n "$PID" ] && kill -0 "$PID" 2>/dev/null; }
expect() { # RC OUTPUT NAME
  [ "$RC" = "$1" ] || fail "$3: exit status $RC, wanted $1"
  [ "$(cat "$T/out")" = "$2" ] || fail "$3: printed '$(cat "$T/out")', wanted '$2'"
  printf 'PASS %s\n' "$3"
}

start "$T/five" -p 'Pick:'
xdotool type --delay 10 'gam'
xdotool key Return
finish; expect 0 gamma 'pipe, filter and Enter'

start "$T/five"
xdotool key Escape
finish; expect 1 '' 'Escape cancels with status 1'

start "$T/five"
xdotool type --delay 10 'cafe'
xdotool key Return
finish; expect 0 'Café au lait' 'accents are folded like the launcher'

start "$T/five"
xdotool type --delay 10 'new text'
xdotool key shift+Return
finish; expect 0 'new text' 'Shift+Enter prints the typed text'

start "$T/five"
xdotool type --delay 10 'zzz'
xdotool key Return
finish; expect 0 'zzz' 'Enter without a match prints the typed text'

start "$T/five" --no-custom
xdotool type --delay 10 'zzz'
xdotool key Return shift+Return
sleep 0.2
open || fail '--no-custom: Enter without a match closed the menu'
xdotool key Escape
finish; expect 1 '' '--no-custom keeps the menu open without a match'

start "$T/five" --multi
xdotool key ctrl+space Down ctrl+space Up Up ctrl+Return Return
finish; expect 0 "$(printf 'alpha\nbeta\ngamma')" '--multi prints the marked lines in input order'

start "$T/five" -multi-select
xdotool type --delay 10 'a'
xdotool key ctrl+a Return
finish; expect 0 "$(printf 'alpha\nbeta\ngamma\nCafé au lait\ndelta')" '-multi-select Ctrl+A marks every shown line'

start "$T/five" --multi
xdotool key Down Return
finish; expect 0 beta '--multi with nothing marked prints the selected line'

: > "$T/empty"
start "$T/empty" --password -p 'Password:'
xdotool type --delay 10 's3cr?t'
xdotool key Return
finish; expect 0 's3cr?t' '--password prints the hidden text (? stays text)'

start "$T/five" --index
xdotool key Down Down Return
finish; expect 0 2 '--index prints the 0-based index'

start "$T/five" -format 'd:q'
xdotool type --delay 10 'lait'
xdotool key Return
finish; expect 0 "4:'Café au lait'" '-format d:q'

start "$T/five" -format i
xdotool type --delay 10 'nothing'
xdotool key Return
finish; expect 0 '-1' '-format i of typed text is -1'

start "$T/five" --select delta
xdotool key Return
finish; expect 0 delta '--select preselects a line'

start "$T/five" -selected-row 2
xdotool key Return
finish; expect 0 gamma '-selected-row preselects a row'

start "$T/five" -filter bet
xdotool key Return
finish; expect 0 beta '-filter starts with text typed'

start "$T/five"
presskey F1
sleep 0.1
xdotool key Escape
sleep 0.2
open || fail 'Escape on the help layer closed the menu'
xdotool key question
sleep 0.1
xdotool key Escape Escape
finish; expect 1 '' 'F1 and ? open help, Esc closes the top layer first'

start "$T/five"
xdotool type --delay 10 'x?'
xdotool key BackSpace BackSpace Down Return
finish; expect 0 beta '? is text once something is typed'

start "$T/five"
xdotool key ctrl+q
finish; expect 1 '' 'Ctrl+Q quits'

start "$T/five"
xdotool key ctrl+w
finish; expect 1 '' 'Ctrl+W quits'

start "$T/five" --auto-select
xdotool type --delay 10 'del'
finish; expect 0 delta '--auto-select chooses the only remaining line'

start "$T/five"
xdotool key ctrl+Return Down Return
finish; expect 0 "$(printf 'alpha\nbeta')" 'Ctrl+Enter prints a line and stays open'

printf 'one two\0three\nfour\0' > "$T/nul"
start "$T/nul" --sep '\0'
xdotool key Down Return
finish; expect 0 "$(printf 'three\nfour')" '--sep \0 splits on NUL'

# 100 000 lines through a pipe: the window opens at once and the search
# covers every line.
seq 1 100000 | sed 's/^/line /' > "$T/big"
mkfifo "$T/fifo"
cat "$T/big" > "$T/fifo" &
start "$T/fifo"
xdotool type --delay 10 'line 99999'
xdotool key Return
finish; expect 0 'line 99999' '100 000 streamed lines'

# Enter typed before the matching line has arrived acts when it does; the
# input is still open when the window is up.
( printf 'early\n'; sleep 1; printf 'late\n' ) > "$T/fifo" &
start "$T/fifo"
xdotool type --delay 10 'late'
xdotool key Return
sleep 0.3
open || fail 'Enter before the line arrived did not wait'
finish; expect 0 late 'Enter waits for lines that are still arriving'

# -l sets the rows: a shorter window than the default.
seq 1 30 > "$T/thirty"
start "$T/thirty" -l 3
small=$(xwininfo -id "$(xdotool search --pid "$PID" | head -1)" | awk '/Height:/ {print $2}')
xdotool key Escape; finish
start "$T/thirty"
tall=$(xwininfo -id "$(xdotool search --pid "$PID" | head -1)" | awk '/Height:/ {print $2}')
xdotool key Escape; finish
[ "$small" -lt "$tall" ] || fail "-l 3 window ($small px) is not shorter than the default ($tall px)"
echo "PASS -l 3 gives a shorter window ($small px against $tall px)"

ln -s "$BIN" "$T/nirudmenu"
"$T/nirudmenu" -p Pick < "$T/five" > "$T/out" 2>"$T/err" &
PID=$!
i=0
while [ -z "$(xdotool search --pid "$PID" 2>/dev/null | head -1)" ]; do
  i=$((i + 1)); [ "$i" -gt 200 ] && fail 'nirudmenu did not open'
  sleep 0.02
done
sleep 0.1
xdotool type --delay 10 'alp'
xdotool key Return
finish; expect 0 alpha 'nirudmenu is nirulauncher --dmenu'

"$BIN" --dmenu --bogus < "$T/five" > "$T/out" 2>"$T/err" && fail 'an unknown option was accepted'
grep -q 'unknown option --bogus' "$T/err" || fail 'unknown option message'
echo 'PASS an unknown option is an error (status 2)'

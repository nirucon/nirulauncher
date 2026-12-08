#!/bin/sh
# NIRUPANEL against a real X server, with stand-in `tailscale`, `niructl`,
# terminal, `xdg-open` and `xclip` on PATH that record their argv:
#
# 1. The first frame comes at once while `tailscale status` takes 1 s.
# 2. The computers of the same user show; nothing the panel draws as a
#    target overlaps another or leaves the window.
# 3. Right-click and Ctrl+Shift+C copy a computer's address and name, a click
#    runs `ssh NAME` in the terminal, a middle-click opens sftp://NAME/.
# 4. Typing finds key bindings (`niructl keys --json`, read once); Enter
#    runs one through `niructl keys run`; one that closes a window asks first.
# 5. Without the modules, or without Tailscale, nothing is run for them.
# 6. The search finds files (Enter opens one, a right click copies its
#    path) and settings (Enter opens the launcher's view); Esc clears, then
#    closes.
# 7. The clipboard card shows NIRUCLIPBOARD's history; a click copies an
#    entry back.
# 8. The search finds a NIRUSETTINGS setting (from its schema files) as the
#    Top hit, reads its value for the preview, and Enter opens
#    `nirusettings --show ID`; `--find` gives the same best answer.
# 9. It finds a `nirux` command of the manual's command reference: Enter
#    asks once, then runs it in the terminal; a clipboard entry; an open
#    window (Enter switches to it).
# 10. From a key press to the frame with its results takes at most
#    PANEL_KEY_BUDGET_MS (30) in the median.
#
# Usage: panel.sh BIN
# Its own process group: whatever it starts ends with it (tests/pgroup.sh).
# shellcheck disable=SC1091
. "$(dirname "$0")/pgroup.sh"
set -eu
BIN=${1:?usage: panel.sh BIN}
BIN=$(CDPATH='' cd -- "$(dirname "$BIN")" && pwd)/$(basename "$BIN")
BUDGET_MS=${PANEL_FIRST_FRAME_BUDGET_MS:-400}
T=$(mktemp -d)
XVFB_PID=""
PANEL=""
cleanup() {
  [ -z "$PANEL" ] || kill "$PANEL" 2>/dev/null || :
  [ -z "$XVFB_PID" ] || kill "$XVFB_PID" 2>/dev/null || :
  rm -rf "$T"
}
trap cleanup EXIT INT TERM
fail() { echo "FAIL $*"; [ ! -f "$T/err" ] || tail -c 3000 "$T/err"; exit 1; }

mkdir -p "$T/bin" "$T/bin-plain" "$T/home/.config/nirulauncher" "$T/data/applications" \
  "$T/data/nirusettings/schema" "$T/manual" \
  "$T/sysdata" "$T/state/niru" "$T/cache" "$T/run" "$T/home/Documents"
: > "$T/home/Documents/zebra-report.txt"
cat > "$T/state/niru/clipboard.json" <<'JSON'
[{"id": 31, "text": "the newest copied text", "time": 1764100000},
 {"id": 30, "text": "an older one", "time": 1764000000}]
JSON
chmod 0700 "$T/run"
printf '[Desktop Entry]\nType=Application\nName=Paint fixture\nExec=true\n' \
  > "$T/data/applications/paint.desktop"
printf '[Desktop Entry]\nType=Application\nName=A rather long application name that wraps\nExec=true\n' \
  > "$T/data/applications/long.desktop"

# Each stand-in logs its argv (and xclip its input) and answers from a fixture.
log_stub() {
  cat > "$T/bin/$1" <<STUB
#!/bin/sh
PATH=/usr/bin:/bin
printf '%s\n' "\$*" >> "$T/$1.log"
$2
STUB
  chmod +x "$T/bin/$1"
}
log_stub tailscale 'sleep "${TS_SLEEP:-0}"; cat "'"$T"'/status.json"'
log_stub niructl 'case "$1 $2" in "keys --json") cat "'"$T"'/keys.json";; "keys run") ;; *) exit 1;; esac'
log_stub fake-term ''
log_stub xdg-open ''
log_stub nirulauncher ''
log_stub niruclipboard ''
log_stub xclip 'cat >> "'"$T"'/clipboard"; printf "\n" >> "'"$T"'/clipboard"'
log_stub nirusettings 'case "$1" in --get) echo true;; esac'
cat > "$T/data/nirusettings/schema/nirulock.toml" <<'TOML'
format = 1
component = "nirulock"
name = "NIRULOCK"
file = "niruui/lock.toml"
[[setting]]
key = "battery_saver"
type = "bool"
default = false
section = "Lock screen"
group = "Look"
label = "Battery saver"
help = "A simpler lock screen while on battery."
TOML
cat > "$T/manual/16-commands.md" <<'MD'
# Command reference
## nirux
### Install and update
| Command | What it does |
|---|---|
| `nirux rollback` | Switch back to the previous program generation |
| `nirux fleet update HOST...` | Update other machines over SSH |
MD
cp "$T/bin/niructl" "$T/bin-plain/niructl"
cp "$T/bin/fake-term" "$T/bin-plain/fake-term"

cat > "$T/status.json" <<'JSON'
{"BackendState":"Running","MagicDNSSuffix":"ex.ts.net",
 "Self":{"HostName":"box","DNSName":"box.ex.ts.net.","OS":"linux","UserID":7,
   "TailscaleIPs":["100.64.0.1"],"Online":true,"CurAddr":"","Relay":"ams","LastSeen":"0001-01-01T00:00:00Z"},
 "Peer":{
  "k1":{"HostName":"L-5CD4","DNSName":"winwork.ex.ts.net.","OS":"windows","UserID":7,
    "TailscaleIPs":["100.64.0.5"],"Online":false,"Relay":"fra","LastSeen":"2026-11-25T10:00:00Z"},
  "k2":{"HostName":"othala","DNSName":"othala.ex.ts.net.","OS":"linux","UserID":7,
    "TailscaleIPs":["100.64.0.2"],"Online":true,"CurAddr":"1.2.3.4:41641","Relay":"ams"},
  "k3":{"HostName":"mac","DNSName":"mac.ex.ts.net.","OS":"macOS","UserID":7,
    "TailscaleIPs":["100.64.0.3"],"Online":false,"Relay":"hel","LastSeen":"2026-11-25T11:30:00+01:00"},
  "k4":{"HostName":"alpha","DNSName":"alpha.ex.ts.net.","OS":"linux","UserID":7,
    "TailscaleIPs":["100.64.0.4"],"Online":true,"CurAddr":"","Relay":"ams"},
  "k5":{"HostName":"friend","DNSName":"friend.ex.ts.net.","OS":"linux","UserID":99,
    "TailscaleIPs":["100.64.0.9"],"Online":true}}}
JSON
cat > "$T/keys.json" <<'JSON'
{"version":1,"entries":[
 {"keys":"super+Return","label":"Super+Enter","mods":64,"keysym":65293,"action":"terminal","run":null,
  "description":"Open a terminal","group":"Apps and launchers","source":"niruwm","app":null,"conflicts":[]},
 {"keys":"super+q","label":"Super+Q","mods":64,"keysym":113,"action":"close","run":null,
  "description":"Close the focused window","group":"Focus and windows","source":"niruwm","app":null,"conflicts":[]},
 {"keys":"super+shift+s","label":"Super+Shift+S","mods":65,"keysym":115,"action":"screenshot region","run":null,
  "description":"Take a screenshot of a region that you choose with the pointer and save it in the Pictures folder","group":"Screenshots and color","source":"niruwm","app":null,"conflicts":[]}],
 "problems":[]}
JSON
printf 'terminal = ["fake-term"]\n' > "$T/home/.config/nirulauncher/config.toml"

Xvfb ":${XVFB_DISPLAY:-91}" -screen 0 1920x1080x24 -nolisten tcp -noreset >"$T/xvfb.log" 2>&1 &
XVFB_PID=$!
i=0
while [ ! -S /tmp/.X11-unix/X${XVFB_DISPLAY:-91} ]; do
  i=$((i + 1)); [ "$i" -gt 100 ] && { cat "$T/xvfb.log"; exit 1; }
  sleep 0.05
done
export DISPLAY=":${XVFB_DISPLAY:-91}" HOME="$T/home" XDG_CONFIG_HOME="$T/home/.config" XDG_DATA_HOME="$T/data" \
  XDG_DATA_DIRS="$T/sysdata" XDG_STATE_HOME="$T/state" XDG_CACHE_HOME="$T/cache" \
  XDG_RUNTIME_DIR="$T/run" NIRU_UI_SCALE=1 NIRUPANEL_DEBUG=hits NIRUX_MANUAL_DIR="$T/manual"
FULL_PATH="$T/bin:/usr/bin:/bin"

now_ms() { echo $(($(date +%s%N) / 1000000)); }
window() { xdotool search --name '^NIRUPANEL$' 2>/dev/null | head -1; }
last_frame() { grep 'nirupanel: frame' "$T/err" | tail -1; }
# Wait until the last frame matches a pattern (a grep -E expression).
wait_frame() {
  start=$(now_ms)
  until last_frame | grep -Eq "$1"; do
    [ $(($(now_ms) - start)) -lt 5000 ] || fail "no frame with $1"
    sleep 0.05
  done
}
wait_log() {
  start=$(now_ms)
  until [ -f "$T/$1" ] && grep -Fq -- "$2" "$T/$1"; do
    [ $(($(now_ms) - start)) -lt 3000 ] || fail "$1 never got '$2'"
    sleep 0.05
  done
}
# The middle of a target's rectangle: "x y".
centre() {
  last_frame | tr ' ' '\n' | grep -F "$1@" | head -1 | sed 's/.*@//' |
    awk -F, '{ printf "%d %d\n", $1 + $3 / 2, $2 + $4 / 2 }'
}
open_panel() {
  # Keep each session's key timings (step 10).
  [ ! -f "$T/err" ] || grep -o 'key to frame [0-9]* us' "$T/err" | awk '{print $4}' >> "$T/keytimes" || :
  : > "$T/err"
  start=$(now_ms)
  PATH="$1" "$BIN" --panel 2>"$T/err" &
  PANEL=$!
  until grep -q 'nirupanel: frame' "$T/err" 2>/dev/null; do
    [ $(($(now_ms) - start)) -lt 3000 ] || fail "no first frame"
    kill -0 "$PANEL" 2>/dev/null || fail "the panel exited"
  done
  FIRST=$(($(now_ms) - start))
  until [ -n "$(window)" ]; do sleep 0.02; done
  WID=$(window)
  xdotool windowfocus --sync "$WID" 2>/dev/null || :
}
closed() {
  start=$(now_ms)
  while kill -0 "$PANEL" 2>/dev/null; do
    [ $(($(now_ms) - start)) -lt 3000 ] || fail "the panel did not close: $1"
    sleep 0.05
  done
  wait "$PANEL" 2>/dev/null || :
  PANEL=""
}
click() {
  at=$(centre "$2")
  [ -n "$at" ] || fail "no target $2"
  xdotool mousemove --window "$WID" "${at% *}" "${at#* }" click "$1"
}

# 1 and 2: the first frame while Tailscale is slow, then the computers.
export TS_SLEEP=1
open_panel "$FULL_PATH"
[ "$FIRST" -le "$BUDGET_MS" ] || fail "first frame after ${FIRST} ms (budget ${BUDGET_MS} ms)"
last_frame | grep -q 'Computer(' && fail "computers before Tailscale answered"
echo "PASS first frame in ${FIRST} ms while tailscale takes 1 s"
wait_frame 'Computer\(4\)'
last_frame | grep -q 'Computer(5)' && fail "a peer of another user is shown"
last_frame | tr ' ' '\n' | grep '@' | awk -F'@' -v frame="$(last_frame | sed 's/.*frame \([0-9]*x[0-9]*\).*/\1/')" '
  BEGIN { split(frame, wh, "x") }
  { split($2, r, ","); n++; x[n] = r[1]; y[n] = r[2]; w[n] = r[3]; h[n] = r[4]; name[n] = $1
    if (r[1] < 0 || r[2] < 0 || r[1] + r[3] > wh[1] || r[2] + r[4] > wh[2]) { print "outside: " $0; bad = 1 } }
  END {
    for (i = 1; i <= n; i++) for (j = i + 1; j <= n; j++) {
      # Cards (Today, System) hold their own buttons; others must not meet.
      if (name[i] ~ /^(Today|System|Clipboard)$/ || name[j] ~ /^(Today|System|Clipboard)$/) continue
      if (x[i] < x[j] + w[j] && x[j] < x[i] + w[i] && y[i] < y[j] + h[j] && y[j] < y[i] + h[i]) {
        print "overlap: " name[i] " " name[j]; bad = 1 }
    }
    exit bad
  }' || fail "targets overlap or leave the window"
echo "PASS five own computers shown, nothing overlaps"
export TS_SLEEP=0

# 3: copy, then ssh and files.
click 3 'Computer(2)'
wait_log clipboard 100.64.0.2
kill -0 "$PANEL" 2>/dev/null || fail "copying closed the panel"
xdotool key ctrl+shift+c
wait_log clipboard othala
echo "PASS right-click copies the address, Ctrl+Shift+C the name"

# 4: key bindings, read once however much is typed.
xdotool key t e r m i n a l space o p e n
wait_frame 'Key\('
[ "$(grep -c '^keys --json' "$T/niructl.log")" -eq 1 ] || fail "niructl keys --json was not read exactly once"
xdotool key Return
closed "Enter on a key binding"
grep -qx 'keys run super+Return' "$T/niructl.log" || fail "the key binding did not run"
echo "PASS typing finds a key binding and Enter runs it"

open_panel "$FULL_PATH"
wait_frame 'Computer\(2\)'
click 1 'Computer(2)'
closed "ssh"
grep -q 'ssh othala$' "$T/fake-term.log" || fail "no ssh othala in the terminal: $(cat "$T/fake-term.log")"
echo "PASS a click runs ssh in the terminal"

open_panel "$FULL_PATH"
wait_frame 'Computer\(3\)'
click 2 'Computer(3)'
closed "files"
grep -qx 'sftp://mac/' "$T/xdg-open.log" || fail "no sftp://mac/"
echo "PASS a middle-click opens sftp://NAME/"

open_panel "$FULL_PATH"
xdotool key c l o s e space w i n d o w
wait_frame 'Key\('
xdotool key Return
sleep 0.3
grep -q 'keys run super+q' "$T/niructl.log" && fail "closing a window ran without asking"
kill -0 "$PANEL" 2>/dev/null || fail "the panel closed before asking"
xdotool key Return
closed "confirmed key binding"
grep -qx 'keys run super+q' "$T/niructl.log" || fail "the confirmed key binding did not run"
echo "PASS a key binding that closes a window asks once more"

# 6: files and settings in the search; Esc clears, then closes.
open_panel "$FULL_PATH"
xdotool key z e b r a
wait_frame 'File\(0\)'
click 3 'File(0)'
wait_log clipboard "$T/home/Documents/zebra-report.txt"
kill -0 "$PANEL" 2>/dev/null || fail "copying a path closed the panel"
xdotool key Return
closed "Enter on a file"
grep -qx "$T/home/Documents/zebra-report.txt" "$T/xdg-open.log" || fail "the file was not opened: $(cat "$T/xdg-open.log")"
echo "PASS the search finds a file: a right click copies its path, Enter opens it"

open_panel "$FULL_PATH"
xdotool key d i s p l a y s
wait_frame 'Setting\('
xdotool key Escape
wait_frame 'focus Some\(App'
kill -0 "$PANEL" 2>/dev/null || fail "the first Esc closed the panel"
last_frame | grep -q 'Setting(' && fail "Esc did not clear the search"
xdotool key d i s p l a y s
wait_frame 'Setting\('
xdotool key Return
closed "Enter on a setting"
grep -qx -- '--displays' "$T/nirulauncher.log" || fail "the Displays view did not open: $(cat "$T/nirulauncher.log")"
echo "PASS the search finds a setting and Enter opens its view; Esc clears first"

# 7: the clipboard card.
open_panel "$FULL_PATH"
wait_frame 'Clip\(1\)'
click 1 'Clip(0)'
closed "a clipboard entry"
grep -qx 'copy 31' "$T/niruclipboard.log" || fail "the entry was not copied back"
echo "PASS the clipboard card copies an entry back"

# 8: a NIRUSETTINGS setting is the Top hit; its value is read for the
# preview; Enter opens NIRUSETTINGS at it; --find agrees.
open_panel "$FULL_PATH"
xdotool key b a t t e r y space s a v e r
wait_frame 'focus Some\(Top\)'
wait_log nirusettings.log '--get nirulock:battery_saver'
grep 'key to frame' "$T/err" | tail -1 | grep -q 'top Some("Battery saver")' ||
  fail "the Top hit is not the setting: $(grep 'key to frame' "$T/err" | tail -1)"
FOUND=$(PATH="$FULL_PATH" "$BIN" --find 'battery saver' --limit 1 | cut -f2)
[ "$FOUND" = "Battery saver" ] || fail "--find gives '$FOUND'"
xdotool key Return
closed "Enter on a setting of NIRUSETTINGS"
grep -qx -- '--show nirulock:battery_saver' "$T/nirusettings.log" ||
  fail "NIRUSETTINGS did not open at the setting: $(cat "$T/nirusettings.log")"
echo "PASS a NIRUSETTINGS setting is the Top hit with its value, as --find says; Enter opens it"

# 9: a command asks once, then runs in the terminal.
: > "$T/fake-term.log"
open_panel "$FULL_PATH"
xdotool key r o l l b a c k
wait_frame 'Command\(0\)'
xdotool key Return
sleep 0.3
kill -0 "$PANEL" 2>/dev/null || fail "a command ran without asking"
[ -s "$T/fake-term.log" ] && fail "a command ran without asking"
xdotool key Return
closed "confirmed command"
grep -q 'nirux rollback' "$T/fake-term.log" || fail "the command did not run: $(cat "$T/fake-term.log")"
echo "PASS a command of the manual asks once, then runs in the terminal"

open_panel "$FULL_PATH"
xdotool key o l d e r
wait_frame 'Found\(1\)'
xdotool key Return
closed "a clipboard entry found"
grep -qx 'copy 30' "$T/niruclipboard.log" || fail "the found entry was not copied back"
echo "PASS the search finds a clipboard entry and Enter copies it back"

if command -v xlogo >/dev/null 2>&1 && command -v xprop >/dev/null 2>&1; then
  xlogo -geometry 100x100+0+0 >/dev/null 2>&1 &
  LOGO=$!
  i=0
  until LOGO_WIN=$(xdotool search --class xlogo 2>/dev/null | head -1) && [ -n "$LOGO_WIN" ]; do
    i=$((i + 1)); [ "$i" -gt 100 ] && fail "xlogo did not start"
    sleep 0.05
  done
  # No window manager here: name the window as one would.
  xprop -root -f _NET_CLIENT_LIST 32c -set _NET_CLIENT_LIST "$LOGO_WIN"
  open_panel "$FULL_PATH"
  xdotool key x l o g o
  wait_frame 'Window\(0\)'
  xdotool key Return
  closed "Enter on a window"
  kill "$LOGO" 2>/dev/null || :
  xprop -root -remove _NET_CLIENT_LIST
  echo "PASS the search finds an open window and Enter switches to it"
fi

# 10: key press to frame, in the median of every key typed above.
grep -o 'key to frame [0-9]* us' "$T/err" | awk '{print $4}' >> "$T/keytimes" || :
BUDGET_KEY=${PANEL_KEY_BUDGET_MS:-30}
N=$(wc -l < "$T/keytimes")
[ "$N" -ge 20 ] || fail "only $N key timings"
MEDIAN=$(sort -n "$T/keytimes" | awk '{ v[NR] = $1 } END { print int(v[int((NR + 1) / 2)] / 1000) }')
WORST=$(sort -n "$T/keytimes" | tail -1)
[ "$MEDIAN" -le "$BUDGET_KEY" ] || fail "key to frame ${MEDIAN} ms in the median (budget ${BUDGET_KEY} ms)"
echo "PASS key to frame ${MEDIAN} ms in the median of $N keys (slowest $((WORST / 1000)) ms)"

# 5: the modules left out, or no Tailscale: nothing runs for them.
: > "$T/tailscale.log"
: > "$T/niructl.log"
printf 'terminal = ["fake-term"]\n[panel]\nmodules = ["apps", "power"]\n' \
  > "$T/home/.config/nirulauncher/config.toml"
open_panel "$FULL_PATH"
xdotool key t e r m
sleep 1
[ ! -s "$T/tailscale.log" ] || fail "tailscale ran without the computers module"
grep -q 'keys' "$T/niructl.log" && fail "niructl keys ran without the keys module"
xdotool key Escape Escape
closed "Escape"
printf 'terminal = ["fake-term"]\n' > "$T/home/.config/nirulauncher/config.toml"
open_panel "$T/bin-plain"
sleep 1
last_frame | grep -q 'Computer(' && fail "computers without Tailscale"
xdotool key Escape
closed "Escape"
echo "PASS nothing runs for modules that are off or without Tailscale"

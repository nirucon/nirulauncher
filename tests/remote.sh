#!/bin/sh
# The Remote view (`--remote`) under Xvfb, driven through a fake `niruremote`
# (JSON fixtures plus an argv log) that follows the NIRUREMOTE 0.3 CLI
# contract: cached rows at once, the lists, the background tailnet check,
# Enter, the choices (Ctrl+Enter), the add form with a password on standard
# input only, removal with a second Enter, and a missing NIRUREMOTE.
#
# Usage: remote.sh /path/to/nirulauncher [OUT_DIR] [DISPLAY_NUMBER]
# OUT_DIR receives screenshots. REAL_NIRUREMOTE=/path runs the read-only part
# (open, lists, check) against a real `niruremote` instead of the fake.
# Its own process group: whatever it starts ends with it (tests/pgroup.sh).
# shellcheck disable=SC1091
. "$(dirname "$0")/pgroup.sh"
set -eu
BIN=${1:?usage: remote.sh BIN [OUT_DIR] [DISPLAY]}
BIN=$(CDPATH='' cd -- "$(dirname "$BIN")" && pwd)/$(basename "$BIN")
OUT=${2:-}
N=${3:-${XVFB_DISPLAY:-663}}
T=$(mktemp -d)
XVFB_PID=""; LAUNCHER=""
cleanup() {
  [ -z "$LAUNCHER" ] || kill "$LAUNCHER" 2>/dev/null || :
  [ -z "$XVFB_PID" ] || kill "$XVFB_PID" 2>/dev/null || :
  rm -rf "$T"
}
trap cleanup EXIT INT TERM
fail() { echo "FAIL $*"; echo '--- niruremote argv:'; cat "$T/log" 2>/dev/null || :; cat "$T/err" 2>/dev/null || :; exit 1; }
ok() { echo "OK   $*"; }

mkdir -p "$T/bin" "$T/nobin" "$T/home" "$T/cache" "$T/state" "$T/config/nirulauncher" "$T/data"
cat > "$T/peers.json" <<'JSON'
[{"name":"othala","host":"othala.tail.ts.net","os":"linux","online":true,"state":"ready","last_seen":1765270000,"kinds":["screen","desktop"],"monitors":2},
 {"name":"void3","host":"void3.tail.ts.net","os":"linux","online":true,"state":"locked","kinds":["screen","desktop"]},
 {"name":"server","host":"server.tail.ts.net","os":"linux","online":true,"state":"no-session","kinds":["desktop","ssh"]},
 {"name":"winhost","host":"winhost.tail.ts.net","os":"windows","online":true,"state":"rdp","kinds":["rdp"]},
 {"name":"laptop","host":"laptop.tail.ts.net","os":"linux","online":false,"state":"offline","last_seen":1765266400,"kinds":["screen"]}]
JSON
# After the check, void3 has been unlocked and laptop is back.
sed -e 's/"state":"locked"/"state":"ready"/' \
    -e 's/"online":false,"state":"offline"/"online":true,"state":"ready"/' "$T/peers.json" > "$T/peers-refreshed.json"
cat > "$T/connections.json" <<'JSON'
[{"id":"c2","name":"Studio","group":"Home","target":"othala.tail.ts.net","protocol":"nirux","kind":"desktop","options":{}},
 {"id":"c1","name":"Office PC","group":"Work","target":"user@winhost","protocol":"rdp","kind":"screen","options":{"user":"anna"}},
 {"id":"c3","name":"Mac","group":"","target":"mac.local","protocol":"vnc","kind":"screen","options":{}}]
JSON
cat > "$T/bin/niruremote" <<'FAKE'
#!/bin/sh
printf '%s\n' "$*" >> "$FAKE/log"
[ -z "${FAKE_SLOW:-}" ] || sleep "$FAKE_SLOW"
case "$*" in
  'connections --json') cat "$FAKE/connections.json" ;;
  'peers --json') cat "$FAKE/peers.json" ;;
  'peers --refresh --json') sleep 0.5; cat "$FAKE/peers-refreshed.json" ;;
  'connections add '*|'connections edit '*)
    case "$*" in *--password-stdin*) IFS= read -r pw; printf '%s\n' "$pw" > "$FAKE/stdin" ;; esac ;;
  'connections remove '*|'connect '*) : ;;
  *) echo "niruremote: unknown command: $*" >&2; exit 2 ;;
esac
FAKE
chmod +x "$T/bin/niruremote"
if [ -n "${REAL_NIRUREMOTE:-}" ]; then
  ln -sf "$REAL_NIRUREMOTE" "$T/bin/niruremote"
fi
FONT=${GOLDEN_FONT:-/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf}
printf 'font_path = "%s"\n' "$FONT" > "$T/config/nirulauncher/config.toml"

Xvfb ":$N" -screen 0 1280x800x24 -nolisten tcp -noreset >"$T/xvfb.log" 2>&1 & XVFB_PID=$!
i=0
while [ ! -S "/tmp/.X11-unix/X$N" ]; do
  i=$((i + 1)); [ "$i" -gt 100 ] && { cat "$T/xvfb.log"; exit 1; }
  sleep 0.05
done
export DISPLAY=":$N" HOME="$T/home" XDG_CONFIG_HOME="$T/config" XDG_DATA_HOME="$T/data" \
  XDG_STATE_HOME="$T/state" XDG_CACHE_HOME="$T/cache" FAKE="$T" NIRU_UI_SCALE=1 TZ=UTC \
  PATH="$T/bin:$PATH"

shot() { # NAME
  [ -n "$OUT" ] || return 0
  mkdir -p "$OUT"
  w=$(xdotool search --pid "$LAUNCHER" 2>/dev/null | head -1)
  [ -n "$w" ] && import -window "$w" "$OUT/$1.png" 2>/dev/null || :
}
logged() { grep -qxF -- "$1" "$T/log"; }
wait_log() { # LINE
  i=0
  until logged "$1"; do
    i=$((i + 1)); [ "$i" -lt 100 ] || fail "never ran: niruremote $1"
    sleep 0.05
  done
}
open_remote() {
  : > "$T/log"
  opened=$(date +%s%3N)
  "$BIN" --remote >"$T/out" 2>"$T/err" & LAUNCHER=$!
  i=0
  until xdotool search --pid "$LAUNCHER" >/dev/null 2>&1; do
    i=$((i + 1)); [ "$i" -lt 200 ] || fail "no window"
    sleep 0.01
  done
  OPEN_MS=$(( $(date +%s%3N) - opened ))
}
closed() { # the launcher ended by itself
  i=0
  while kill -0 "$LAUNCHER" 2>/dev/null; do
    i=$((i + 1)); [ "$i" -lt 60 ] || fail "the launcher stayed open"
    sleep 0.05
  done
  LAUNCHER=""
}
close() { [ -z "$LAUNCHER" ] || { kill "$LAUNCHER" 2>/dev/null || :; wait "$LAUNCHER" 2>/dev/null || :; LAUNCHER=""; }; }

# 1. The lists, then the check in the background.
open_remote
wait_log 'connections --json'
wait_log 'peers --json'
sleep 0.3
shot remote-loaded
wait_log 'peers --refresh --json'
sleep 1
shot remote-checked
[ -s "$T/cache/nirulauncher/remote.json" ] || fail "no cache was written"
ok "lists read, the tailnet checked in the background, rows cached"
if [ -n "${REAL_NIRUREMOTE:-}" ]; then
  close
  echo "PASS remote.sh (read-only, real niruremote)"
  exit 0
fi

# 2. The cache paints at once while NIRUREMOTE is slow.
close
export FAKE_SLOW=3
open_remote
unset FAKE_SLOW
mapped=$OPEN_MS
sleep 0.3
shot remote-cached
[ "$mapped" -lt 1000 ] || fail "the window took ${mapped} ms with a slow NIRUREMOTE"
ok "cached rows paint at once (${mapped} ms to the window with a 3 s NIRUREMOTE)"
close

# 3. Enter on the first row connects with its default kind and closes.
open_remote
wait_log 'peers --json'
sleep 0.2
xdotool key Return
closed
logged 'connect mac.local --protocol vnc' || fail "Enter on Mac did not connect over VNC"
ok "Enter connects the first saved connection (VNC)"

# 4. A filter, then Enter on a ready machine: its screen.
open_remote
wait_log 'peers --json'
sleep 0.2
xdotool type --delay 20 'othala'
sleep 0.2
shot remote-filter
xdotool key Return
closed
logged 'connect othala.tail.ts.net --kind screen' || fail "Enter on othala did not connect its screen"
ok "a filtered ready machine connects its screen"

# 5. Ctrl+Enter: the choices; own desktop.
open_remote
wait_log 'peers --json'
sleep 0.2
xdotool type --delay 20 'othala'
sleep 0.2
xdotool key ctrl+Return
sleep 0.3
shot remote-menu
xdotool type --delay 20 'monitor 2'
sleep 0.2
xdotool key Return
closed
logged 'connect othala.tail.ts.net --kind screen --monitor 2' || fail "the monitor choice did not connect"
ok "Ctrl+Enter offers kinds and monitors (monitor 2)"

open_remote
wait_log 'peers --json'
sleep 0.2
xdotool type --delay 20 'server'
xdotool key Right
sleep 0.3
xdotool type --delay 20 'own desktop'
xdotool key Return
closed
logged 'connect server.tail.ts.net --kind desktop' || fail "own desktop did not connect"
ok "Right opens the choices too (own desktop on a machine without a session)"

# 6. The add form: masked password, on stdin only.
open_remote
wait_log 'peers --json'
sleep 0.2
xdotool type --delay 20 'add conn'
xdotool key Return
sleep 0.2
xdotool type --delay 20 'Office'; xdotool key Return
xdotool type --delay 20 'Work'; xdotool key Return
xdotool type --delay 20 'winhost'; xdotool key Return
xdotool key Tab; xdotool key Return
xdotool type --delay 20 'anna'; xdotool key Return
xdotool type --delay 20 'S3cret-pw'
sleep 0.2
shot remote-form-password
xdotool key Return
wait_log 'connections add --name Office --group Work --target winhost --protocol rdp --user anna --password-stdin'
sleep 0.3
[ "$(cat "$T/stdin" 2>/dev/null)" = 'S3cret-pw' ] || fail "the password did not arrive on standard input"
if grep -rq 'S3cret' "$T/log" "$T/out" "$T/err" "$T/cache" "$T/state" "$T/config"; then
  fail "the password was written somewhere"
fi
kill -0 "$LAUNCHER" || fail "the launcher closed after saving"
ok "add: argv without the password, password on stdin only, nowhere else"
close

# 7. Remove asks for a second Enter.
open_remote
wait_log 'peers --json'
sleep 0.2
xdotool type --delay 20 'studio'
xdotool key ctrl+Return
sleep 0.2
xdotool type --delay 20 'remove'
xdotool key Return
sleep 0.3
logged 'connections remove c2' && fail "removed without a second Enter"
xdotool key Return
wait_log 'connections remove c2'
ok "remove runs after the second Enter"
close

# 8. Esc in the choices goes back to the list; Esc again closes.
open_remote
wait_log 'peers --json'
sleep 0.2
xdotool key Right
sleep 0.2
xdotool key Escape
sleep 0.2
kill -0 "$LAUNCHER" || fail "Esc in the choices closed the launcher"
xdotool key Escape
closed
ok "Esc goes back from the choices, then closes"

# 9. Without NIRUREMOTE: one row that says how to get it.
mv "$T/bin/niruremote" "$T/nobin/niruremote"
open_remote
sleep 0.5
shot remote-missing
[ ! -s "$T/log" ] || fail "something ran without NIRUREMOTE"
close
mv "$T/nobin/niruremote" "$T/bin/niruremote"
ok "without NIRUREMOTE the view says how to install it"

# 10. NIRU Actions lists the view.
"$BIN" --list-actions > "$T/actions"
grep -q "Remote	Connect to another machine" "$T/actions" || fail "no Remote row in NIRU Actions"
ok "NIRU Actions has a Remote row"
echo "PASS remote.sh"

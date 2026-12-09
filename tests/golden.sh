#!/bin/sh
# Golden images of NIRULAUNCHER in a private Xvfb with a fake home, a fixed
# font and four themes: the Apps view (empty and with a search), Settings,
# Quick Settings, emoji, colors, Modes, Remote and its choices, the help layer,
# and `--dmenu` (a list, a
# search, multi-select, a password and its help). Compare two runs with
# NIRUKIT's tools/golden-compare.py; a binary without `--dmenu` or the help
# layer simply leaves those images out.
#
# Usage: golden.sh BINARY OUT_DIR [DISPLAY_NUMBER]
# Its own process group: whatever it starts ends with it (tests/pgroup.sh).
# shellcheck disable=SC1091
. "$(dirname "$0")/pgroup.sh"
set -eu
BIN=$(CDPATH='' cd -- "$(dirname "$1")" && pwd)/$(basename "$1")
HERE=$(CDPATH='' cd -- "$(dirname "$0")" && pwd)
# Function keys through XTest: older xdotool sends `key F1` as Alt+F1
# (tests/presskey.py).
presskey() { python3 -I "$HERE/presskey.py" "$@"; }
OUT=$2
N=${3:-${XVFB_DISPLAY:-90}}
D=":$N"
mkdir -p "$OUT"; OUT=$(cd "$OUT" && pwd)
SB=$(mktemp -d)
PIDS=""
cleanup() { for p in $PIDS; do kill "$p" 2>/dev/null || :; done; rm -rf "$SB"; }
trap cleanup EXIT INT TERM
export HOME="$SB/home" XDG_CONFIG_HOME="$SB/config" XDG_DATA_HOME="$SB/data" \
  XDG_DATA_DIRS="$SB/sysdata" XDG_CACHE_HOME="$SB/cache" XDG_STATE_HOME="$SB/state" \
  NIRU_UI_SCALE=1 TZ=UTC PATH="$SB/bin:$PATH"
mkdir -p "$HOME" "$XDG_CONFIG_HOME/niruwm" "$XDG_CONFIG_HOME/nirulauncher" \
  "$XDG_DATA_HOME/applications" "$XDG_DATA_DIRS" "$XDG_CACHE_HOME" "$XDG_STATE_HOME" "$SB/bin"
for app in Calculator Files Firefox 'Text Editor' Terminal 'Image Viewer'; do
  printf '[Desktop Entry]\nType=Application\nName=%s\nComment=The %s fixture\nExec=true\n' \
    "$app" "$app" > "$XDG_DATA_HOME/applications/$(echo "$app" | tr ' ' -).desktop"
done
# Providers answer at once with nothing.
for name in niructl nirux niruclip nirushare tailscale wpctl xrandr nirunotify \
  bluetoothctl powerprofilesctl nmcli xinput nirubar niruscreensaver nirudemo; do
  printf '#!/bin/sh\nexit 0\n' > "$SB/bin/$name"; chmod +x "$SB/bin/$name"
done
# The Modes view reads NIRUWM's mode list (the phase 9 contract).
cat > "$SB/bin/niructl" <<'EOF'
#!/bin/sh
[ "$*" = "mode list --json" ] || exit 0
cat <<'JSON'
[{"name":"normal","label":"Normal","icon":"N","description":"No mode","active":false,"takes_minutes":false},
{"name":"focus","label":"Focus","icon":"F","description":"Do not disturb, with an optional timer","active":true,"takes_minutes":true},
{"name":"meeting","label":"Meeting","icon":"M","description":"Microphone and camera check, do not disturb","active":false,"takes_minutes":false},
{"name":"present","label":"Present","icon":"P","description":"Presenting","active":false,"takes_minutes":false},
{"name":"studio","label":"Studio","icon":"S","description":"Studio mode, automatic while REAPER is open","active":false,"takes_minutes":false},
{"name":"game","label":"Game","icon":"G","description":"Performance power profile and do not disturb","active":false,"takes_minutes":false}]
JSON
EOF
chmod +x "$SB/bin/niructl"
# The Remote view reads NIRUREMOTE's lists (the 0.3 contract).
cat > "$SB/bin/niruremote" <<'EOF'
#!/bin/sh
case "$*" in
  'connections --json') cat <<'JSON'
[{"id":"c2","name":"Studio","group":"Home","target":"othala.tail.ts.net","protocol":"nirux","kind":"desktop","options":{}},
{"id":"c1","name":"Office PC","group":"Work","target":"user@winhost","protocol":"rdp","kind":"screen","options":{}}]
JSON
  ;;
  'peers --json'|'peers --refresh --json') cat <<'JSON'
[{"name":"othala","host":"othala.tail.ts.net","os":"linux","online":true,"state":"ready","kinds":["screen","desktop"],"monitors":2},
{"name":"void3","host":"void3.tail.ts.net","os":"linux","online":true,"state":"locked","kinds":["screen","desktop"]},
{"name":"server","host":"server.tail.ts.net","os":"linux","online":true,"state":"no-session","kinds":["desktop","ssh"]},
{"name":"laptop","host":"laptop.tail.ts.net","os":"linux","online":false,"state":"offline","kinds":["screen"]}]
JSON
  ;;
esac
EOF
chmod +x "$SB/bin/niruremote"
FONT=${GOLDEN_FONT:-/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf}
printf 'font_path = "%s"\n' "$FONT" > "$XDG_CONFIG_HOME/nirulauncher/config.toml"
Xvfb "$D" -screen 0 1920x1080x24 -nolisten tcp -noreset >"$SB/xvfb.log" 2>&1 &
PIDS="$PIDS $!"
i=0
while [ ! -S "/tmp/.X11-unix/X$N" ]; do
  i=$((i + 1)); [ "$i" -gt 100 ] && { cat "$SB/xvfb.log"; exit 1; }
  sleep 0.05
done
export DISPLAY="$D"
shot() { # WINDOW FILE
  eval "$(xwininfo -id "$1" | awk '/Absolute upper-left X:/ {print "X=" $4} /Absolute upper-left Y:/ {print "Y=" $4} /Width:/ {print "WW=" $2} /Height:/ {print "HH=" $2}')"
  ffmpeg -loglevel error -y -f x11grab -draw_mouse 0 -video_size "${WW}x${HH}" -i "$D+$X,$Y" -frames:v 1 "$2"
}
win() {
  n=0
  while :; do
    w=$(xdotool search --pid "$1" 2>/dev/null | head -1)
    [ -n "$w" ] && { echo "$w"; return 0; }
    n=$((n + 1)); [ "$n" -lt 150 ] || return 1
    kill -0 "$1" 2>/dev/null || return 1
    sleep 0.02
  done
}
# view NAME KEYS... -- ARGS: open, type KEYS (xdotool key names, or
# "type:TEXT"; function keys go through presskey), take NAME.png, close.
view() {
  name=$1; shift
  keys=""
  while [ "$1" != -- ]; do keys="$keys $1"; shift; done
  shift
  "$BIN" "$@" < "${STDIN:-/dev/null}" >/dev/null 2>>"$SB/err" &
  p=$!; PIDS="$PIDS $p"
  w=$(win "$p") || { kill "$p" 2>/dev/null || :; echo "skip $name ($*)"; return 0; }
  sleep 0.4
  for k in $keys; do
    case $k in
      type:*) xdotool type --delay 5 "$(echo "${k#type:}" | tr '_' ' ')" ;;
      F[0-9]|F[0-9][0-9]) presskey "$k" ;;
      *) xdotool key "$k" ;;
    esac
  done
  sleep 0.3
  shot "$w" "$OUT/$name.png"
  kill "$p" 2>/dev/null || :
  wait "$p" 2>/dev/null || :
}
printf 'alpha\nbeta\ngamma\nCafé au lait\ndelta\nepsilon\nzeta\n' > "$SB/menu"
for theme in niru-noir niru-forest-vigil niru-nord niru-carl-larsson; do
  printf 'theme = "%s"\n' "$theme" > "$XDG_CONFIG_HOME/niruwm/config.toml"
  view "apps-$theme" -- --apps
  view "apps-search-$theme" type:fi -- --apps
  view "settings-$theme" -- --settings
  view "quick-$theme" -- --quick
  view "emoji-$theme" type:heart -- --emoji
  view "colors-$theme" -- --colors
  view "modes-$theme" -- --modes
  view "remote-$theme" -- --remote
  view "remote-menu-$theme" type:othala ctrl+Return -- --remote
  "$BIN" --dmenu --version >/dev/null 2>&1 || continue
  view "help-apps-$theme" F1 -- --apps
  STDIN="$SB/menu" view "dmenu-$theme" -- --dmenu -p Pick:
  STDIN="$SB/menu" view "dmenu-search-$theme" type:ta -- --dmenu -p Pick:
  STDIN="$SB/menu" view "dmenu-multi-$theme" ctrl+space Down ctrl+space -- --dmenu --multi
  STDIN=/dev/null view "dmenu-password-$theme" type:secret -- --dmenu --password -p Password:
  STDIN="$SB/menu" view "dmenu-help-$theme" F1 -- --dmenu -l 3
done
echo "golden: $(ls "$OUT" | wc -l) images in $OUT"

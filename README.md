# NIRU Launcher

Keyboard-first launcher for applications, windows, web search, settings and NIRU Actions on the NIRUX desktop.

**Status: beta** · Part of the [NIRUX](https://github.com/nirucon/nirux) suite · [MIT License](LICENSE)

![NIRU Launcher](docs/screenshots/main.png)

## About

NIRU Launcher (`nirulauncher`) is the one keyboard entry point to NIRUX. It
starts applications, switches windows, searches the web, opens Quick Settings
and runs NIRU Actions: practical system actions such as display profiles,
power, Wi-Fi, Bluetooth, sound, themes and diagnostics.

It is one process per invocation: no daemon, no indexing service and no network
access of its own. Settings views are thin front ends over the same `niructl`,
`nirux` and system providers the rest of the suite uses, so there is never a
second, competing settings implementation.

## Features

- NIRUPANEL (`Super+Space`, `nirulauncher --panel`): a floating panel in
  the middle of the screen with a retro logo, app search over icons, and
  modules for today (weather and events from NIRUTODAY), the system, updates,
  what plays in NIRUAMP, the clipboard history, recent notifications, your
  Tailscale computers (ssh, files, copy the address), quick switches (do not
  disturb, night light, Wi-Fi, Bluetooth) and power. One search finds apps,
  open windows, every NIRUSETTINGS setting, settings and actions, `nirux`
  and `niructl` commands, key bindings, computers, clipboard entries,
  notifications, manual topics and files at once, in groups, with the best
  answer first as the **Top hit** and a preview of the focused result (a
  setting's value and help, the start of a text file). Choose and order the
  modules in `[panel]`.
- One search engine for the suite: NIRULAUNCHER, NIRUPANEL and NIRUSETTINGS
  match and rank with `nirukit::search`, so the same words give the same
  best answer. `--find QUERY` prints that answer without a window.
- Application search with multi-word, keyword, diacritic-insensitive and
  conservative fuzzy matching, favourites, pins and launch-history ranking.
- Window switcher and workspace-grouped overview.
- Dedicated web search with seventeen built-in engines, aliases (`gh niruwm`)
  and your own engines in a few lines of TOML.
- NIRU Actions: a grouped catalogue of system, display, power, appearance,
  wallpaper, Wi-Fi, workspace and window actions, plus saved actions.
- Deterministic intent phrases ("lock", "focus mode", "volume up") in English,
  Swedish and more, without any model or network.
- Settings views: Wi-Fi, wired Ethernet, Bluetooth, sound and event sounds,
  microphone, displays, power, themes, timing, input, key bindings and Health.
- Keybinding cheat sheet (`Super+/`): every key in effect with words, search
  by words or keys, Enter runs a binding, Ctrl+R tells what a key does,
  clashes are marked.
- Emoji and symbol picker (`Super+.`, or `:name` in the unified view): color
  emoji, ©, ®, ™, arrows, °, ±, currency and typographic quotes, English and
  Swedish names, recents first, skin tones, pasted where you were typing.
- Colors view: the last colors picked with `nirushot pick` (`Super+Ctrl+C`).
- Demos (`--demos`, *Demos* in NIRU Actions and NIRUX Settings, or the word
  `demos`): the fullscreen NIRUX demos of NIRUDEMO with title, length and
  description; Enter plays one. The word `demo` (or `nirudemo`, `spela demo`)
  offers *Play demo*, which plays the default demo.
- Modes view (`--modes`, *Modes* in NIRU Actions and NIRUX Settings): the
  work modes of NIRUWM (Default, Meeting, Focus, Strict focus, Studio,
  Evening, Present, Game, then your own `[[modes.custom]]` modes under
  *Your modes*) with their Nirufont icon (Solid for the active one),
  description and the active one first. Enter turns one on; Enter on the
  active one or on Default returns to this computer's normal state. Modes
  that take minutes have a timer row (no timer, 25, 50, 90 min); Focus and
  Strict focus start at 25 minutes, a mode with a configured timer at that.
  *Save current as this computer's default* (after a second Enter) runs
  `niructl mode baseline save`. Typing "meeting", "focus", "strict" or
  "evening" in the main search offers that mode directly.
- Remote view (`--remote`, *Remote* in NIRU Actions and *Remote desktop…* in
  the Tailscale view): NIRUREMOTE's saved connections, grouped, then the
  tailnet's machines with the state NIRUREMOTE reports (ready, locked, no
  session, offline, update needed, SSH denied, ...) and the kinds each offers
  (my screen, own desktop, RDP, VNC, SSH). Enter connects with the row's
  default kind; Ctrl+Enter or Right offers the kinds, a monitor, edit, remove,
  save and copy. Add and edit is a short form; a password is typed masked and
  handed to NIRUREMOTE on standard input, which keeps it in the login keyring.
  The last list shows at once and the tailnet is checked in the background.
- *Layouts* in NIRU Actions opens NIRULAYOUT, which shows every window
  layout as a live picture of the current workspace.
- Manual view (`--manual`, *Manual* in NIRU Actions, or the phrases `manual`,
  `help`, `hjälp`): the chapters and headings of the installed NIRUX manual,
  searchable by heading and by the text under it; Enter opens the chapter at
  that heading with `nirux manual`.
- File search (`--files`, *Find files* in NIRU Actions, or `/ name` in the
  unified view): your home folder through `plocate`, `fd` or a bounded
  built-in walk, recently used files first, without hidden folders, caches
  and build output. Enter opens, Ctrl+Enter opens the folder, Shift+Enter
  copies the path.
- Quick Settings and NIRU Actions show the current state of NIRUWM's studio
  mode and window swallowing and toggle them (`niructl studio toggle`,
  `niructl swallow toggle`); intent phrases `studio mode` / `studioläge`.
- Calculator row (`2+2*3`, `15% of 240`), copied with Enter.
- Optional OpenCode handoff through `niructl agent`, never auto-approved.
- HiDPI scaling from `Xft.dpi`, dead-key composition and AltGr levels.

## Requirements

- Debian, Arch or Void Linux (glibc), x86_64, with X11.
- A monospaced font through fontconfig, or `font_path`: Nirufont Mono by
  default (with its view icons), else JetBrainsMono Nerd Font, JetBrains
  Mono or DejaVu Sans Mono.
- Optional: Noto Color Emoji for color emoji (without it the picker shows
  names and the text symbols), `niructl` (NIRUWM) for actions and settings, NetworkManager or
  `wpa_supplicant` for Wi-Fi, `xclip` for the calculator, `opencode` for the
  agent handoff.
- Building from source: Rust and `cargo`.

## Installation

### With NIRUX

NIRU Launcher is a core component. `nirux install` installs it with the rest of
the suite and `nirux update` keeps it current. See the
[NIRUX README](https://github.com/nirucon/nirux#installation).

### Standalone

```sh
git clone https://github.com/nirucon/nirulauncher
cd nirulauncher
./install.sh            # download the released binary and verify its checksum
./install.sh --build    # or build from this checkout (needs cargo)
```

The binary goes to `~/.local/bin` (override with `NIRULAUNCHER_PREFIX`) and the
example configuration to `~/.config/nirulauncher/` when none exists. The
installer refuses to replace a NIRUX-managed copy; use `nirux update` there.

## Usage

Default NIRUWM keys:

| Keys | View |
|---|---|
| `Super+Space` | NIRUPANEL |
| `Super+P` | Applications |
| `Super+Shift+P` (also `Super+Shift+B`, `Super+Shift+M`) | Applications, windows, actions and settings in one view |
| `Super+A` | NIRU Actions |
| `Super+S` | Web search |
| `Super+V` | Clipboard history |
| `Super+O` | File search |
| `Super+/` or `Super+F1` | Keybinding cheat sheet |
| `Super+Shift+F1` | The NIRUX manual |
| `Super+.` | Emoji and symbols |
| `Alt+Tab`, `Super+W`, `Super+grave` | Window switcher |
| `Super+E` | Workspace overview |
| `Ctrl+Alt+W` | Window jump |
| `Super+Shift+N` | Quick note |

On Swedish, German and similar layouts `/` is `Shift+7`, so use `Super+F1` for
the cheat sheet there. `nirux manual launcher` describes every view.

Inside the launcher: ↑/↓ and Tab move, PageUp/PageDown page, Home/End jump,
Enter opens, Escape closes, Ctrl+Backspace deletes a word, Ctrl+P pins or
unpins a row and Ctrl+S saves an app or command row as a NIRU Action.

The keys every NIRUX app shares work here too: `F1` (or `?` while the
search field is empty) shows the keys of the open view, Escape closes that
help layer before the window, Ctrl+Q and Ctrl+W quit, and Ctrl+F returns to
the search field (it is always active). `/` stays text: it starts a file
search. In the quick note, the OpenCode prompt and web search `?` is always
text. NIRUPANEL, the overview and window hints also quit on Ctrl+Q and
Ctrl+W.

Each view can be opened directly:

| Option | View |
|---|---|
| `--apps` | Application search (default); `--apps --query TEXT` opens it with TEXT typed |
| `--actions` / `--system-actions` | Grouped NIRU Actions / the focused actions view |
| `--windows` | Window switcher |
| `--overview` | Workspace overview with thumbnails (Super+E in NIRUWM); see below |
| `--search [PHRASE]` | Web search, optionally with the phrase filled in |
| `--quick` | Quick Settings |
| `--clipboard` | Clipboard history |
| `--keys` | Keybinding cheat sheet |
| `--emoji` | Emoji and symbol picker |
| `--colors` | The last picked colors, and Pick color |
| `--manual` | The NIRUX manual: chapters and headings, searchable |
| `--files` | File search in the home folder, recent files first |
| `--settings` | NIRUX Settings: appearance, wallpaper, displays, audio, keys, timing, bar, screensaver, demos, modes |
| `--themes`, `--displays`, `--power`, `--timing`, `--input` | Single settings views |
| `--bar` | The bar's modules and settings: Enter turns a module on or off, Alt+Up/Down moves it, and the rows below switch position, icons, window title, date, time, tray and panels. Changes go through `nirubar --modules` and `--set` into `~/.config/niruwm/config.toml` (comments kept), and the bar reloads at once |
| `--screensaver` | The screensaver's scenes: the chosen one first with a Preview row, then the others (Enter chooses one). Rows below choose which scenes shuffle may pick and step through the clock layout, clock panel, track line, seconds per photo and reduced motion. Changes go through `niruscreensaver --set` and `--shuffle` into `~/.config/niruui/screensaver.toml` (comments kept) |
| `--demos` | The NIRUDEMO demos read from `nirudemo --list` (title, length as m:ss, description); Enter plays the chosen one with `nirudemo NUMBER`. Without NIRUDEMO the view says it is not installed (run `nirux update`) |
| `--modes` | The work modes from `niructl mode list --json`: the active one first, Enter turns a mode on, Enter on the active one or Default returns to this computer's normal state (`niructl mode default`; `mode clear` with an older NIRUWM whose list starts with Normal). A mode that takes minutes has a timer row (no timer, 25, 50, 90 min) that the next Enter on that mode uses. A NIRUWM with baselines adds *Save current as this computer's default* (`niructl mode baseline save`, Enter twice). With an older NIRUWM the view says it has no mode list yet |
| `--remote` | NIRUREMOTE: saved connections by group, then the tailnet's machines with their state (`niruremote connections --json`, `peers --json`, then `peers --refresh --json` in the background; the last answer is cached in `~/.cache/nirulauncher/remote.json` and shown at once). Enter runs `niruremote connect HOST` (a saved connection: `connect ID`, so NIRUREMOTE adds its options and keyring password) with the row's default kind; Ctrl+Enter or Right lists the choices (my screen, a monitor, own desktop, RDP, VNC, SSH, edit, remove with a second Enter, save as a connection, copy the address); Ctrl+R checks the machines again. *Add connection…* asks name, group, target, protocol (Tab cycles), kind, user and password, and runs `niruremote connections add|edit … [--password-stdin]` with the password on standard input only. Without NIRUREMOTE the view says how to install it |
| `--wifi`, `--wired`, `--bluetooth`, `--tailscale` | Network and devices |
| `--sound`, `--microphone` | Outputs, inputs, streams, event sounds, microphone test |
| `--clip` | NIRUCLIP capture profiles, overlays, sound only, tutorial (keys and clicks shown), drawing on the screen, the replay buffer, video tools and the editor, camera check and preview, MP4/GIF export and sharing, recovery and status, inputs of a multichannel interface |
| `--share`, `--share-pair` | NIRUSHARE devices, inbox, pairing and Discord webhooks |
| `--health` | Installed/running, session, audio, network, display and capture status |
| `--agent` | Short OpenCode prompt, then a centred terminal |
| `--hints` | Label every visible window; type a label to focus it (`[hints] style`: letters or numbers) |
| `--note` | One-line quick note to the inbox file (`[note] file`), optionally also to Discord or a device through NIRUSHARE |
| `--note --stdin` | Save standard input to the inbox without a window and print the inbox path (exit 1 when empty) |
| `--apps --query TEXT --launch-best` | Start the app TEXT clearly means, or open the Apps view with TEXT typed (see below) |

Non-interactive helpers: `--list`, `--list-actions`, `--list-search`,
`--wifi-status`, `--wifi-scan`, `--wired-status`, `--list-files QUERY`,
`--find QUERY [--json] [--kinds app,setting,...] [--limit N] [--bench]`
(the merged search across kinds, the order NIRUPANEL's Top hit and the
unified view use), `--check-config` and `--version`.

### In scripts: `--dmenu` (dmenu and rofi -dmenu)

`nirulauncher --dmenu` reads lines from standard input, shows them in the
launcher's window (same theme, font and size), and prints the chosen line.
Escape exits with status 1, as dmenu and rofi do, so existing scripts work
when `dmenu` or `rofi -dmenu` is replaced by it:

```sh
choice=$(printf 'Lock\nLog out\nReboot\n' | nirulauncher --dmenu -p 'Session:') || exit
pass=$(nirulauncher --dmenu --password -p 'Password:' < /dev/null)
files=$(ls | nirulauncher --dmenu --multi)
```

`./install.sh` also installs `nirudmenu`, a link that is the same as
`nirulauncher --dmenu`, so `ln -s "$(command -v nirudmenu)" ~/.local/bin/dmenu`
makes old scripts use it unchanged. Matching is the launcher's: every word
must match, and an exact line, then the start, a word, text inside the
line, and last the letters in order rank first, with accents folded (`cafe`
finds `Café`). Lines that match equally well keep their input order.
Input is streamed: the window is up within a few milliseconds and a list of
100 000 lines arrives while you type.

Keys: Enter prints the selected line (or the typed text when nothing
matches), Shift+Enter prints the typed text, Ctrl+Enter prints the line and
stays open, F1 shows the keys, Escape cancels. With `--multi`, Ctrl+Space
or Ctrl+Enter marks a line, Ctrl+A marks every shown line, and Enter prints
the marked lines in input order. Up, Down, Tab, Ctrl+N, Ctrl+P, PageUp,
PageDown, Home and End move; Backspace, Ctrl+H, Ctrl+Backspace and Ctrl+U
edit; Ctrl+C cancels.

| Option | Meaning | dmenu | rofi -dmenu |
|---|---|---|---|
| `-p TEXT`, `--prompt TEXT` | Prompt before the search field | `-p` | `-p` |
| `-l N`, `--lines N` | Rows in the list (default: `max_rows`; fewer when the input is shorter) | `-l` | `-l` |
| `-i` | Case-insensitive (the default here) | `-i` | `-i` |
| `--case-sensitive` | Case-sensitive, accents not folded | default | `-case-sensitive` |
| `--multi` | Multi-select | Ctrl+Enter | `-multi-select` |
| `--password` | Hide the typed text and print it | patch | `-password` |
| `--index` | Print the 0-based index | | `-format i` |
| `--format FMT` | `s` text, `i` index, `d` 1-based index, `q` quoted text, `f` typed text, `F` quoted typed text (typed text has index -1) | | `-format` |
| `-m N\|NAME`, `--mon`, `--monitor` | Monitor by number (0 is the primary) or RandR name; negative or unset: the monitor with the pointer | `-m` | `-m` |
| `-b` | At the bottom of the monitor | `-b` | |
| `--selected-row N` | Preselect line N (0-based) | | `-selected-row` |
| `--select TEXT` | Preselect the first line equal to TEXT (else the first containing it) | | `-select` |
| `--filter TEXT` | Start with TEXT typed | | `-filter` |
| `--mesg TEXT` | A message in the footer | | `-mesg` |
| `--no-custom` | Only lines from the list can be chosen | | `-no-custom`, `-only-match` |
| `--auto-select` | Choose the only remaining line by itself | | `-auto-select` |
| `--sep C` | Line separator (`\n` by default, `\0` for NUL) | | `-sep` |
| `--window-title TEXT` | The window title (default `NIRULANCHER`, which window rules match) | | `-window-title` |

Each option also works with one dash (`-multi-select`, `-format`) or two,
and long options take `--name=value`. Accepted and ignored, because the
look comes from the NIRUX theme: dmenu's `-f -fn -nb -nf -sb -sf -w` (and
the `-nhb -nhf -shb -shf -c -x -y` patches) and rofi's `-dmenu -theme
-theme-str -font -matching -a -u -location -width -sync -markup-rows
-no-fixed-num-lines -normal-window -kb-*`. Not supported: dmenu's one-line
horizontal bar (the list is always vertical; `-l 0` gives the default
list), embedding with `-w`, pasting the selection with Ctrl+Y or
Shift+Insert, rofi's modes other than `-dmenu`, its icons, markup and
custom keys that exit with status 10 to 28. Unknown options are an error
(status 2), as are a missing display and other failures.

While a menu is open it owns the launcher's name, so NIRULOCK closes it
(status 1) before it locks and `Super+P` brings it forward instead of
opening a second window; when a launcher is already open the menu still
works.

**Workspace overview (`Super+E`).** A NIRUWM with the overview saves a small
picture of each tag when you leave it and, on Super+E, writes the state of
every monitor to `$XDG_RUNTIME_DIR/niruwm/overview/` and opens
`nirulauncher --overview`. The overview shows, on the focused monitor, one
section per monitor and one card per tag that has windows (plus the tag on
screen): its picture, the tag number and the first window titles. Number keys
1 to 9 (0 is tag 10) go straight to that tag on the focused monitor, the
arrows, Tab, Home and End move, Enter or a click on a card goes there, and
Escape or a click outside closes. Going there runs
`niructl do goto MONITOR TAG [WINDOW]`, which also focuses the window that
was focused on that tag. A workspace in the Scroll layout is drawn as its
whole strip of columns: the picture sits where the screen is on the strip,
and each column off screen is a framed placeholder with its window's class
and title (NIRUWM 0.43 or newer). A tag without a picture yet shows a plain card;
without any state from NIRUWM a short message says so. Nothing is composited
or animated, and the pictures never leave the runtime directory.

**Start the app a phrase means (`--launch-best`).** NIRUDICTATE's voice
commands ("open nirunote", "starta miniräknare") run
`nirulauncher --apps --query TEXT --launch-best`. The apps are ranked exactly
as in the Apps view. The first one is started, and `launched<TAB>Name` is
printed, only when the match is clear: the whole name (spaces, case and
accents ignored, so "niru note" is NIRUNOTE), a whole keyword or the start of
the name, the start of a word in the name or keywords, or text inside the
name, and no other app matches as well. When several match equally well
("terminal" with three terminal emulators), a pinned favourite or clearly more
use (at least twice the launches recently) decides; otherwise the Apps view
opens with the text typed and `shown` is printed. Loose matches (letters in
order) and queries shorter than three characters never start anything.

**Share and Discord.** With NIRUSHARE 0.4.0 or newer, the Share view lists
every Discord webhook configured in `~/.config/nirushare/webhooks.toml` as
*Share clipboard to Discord · NAME* (or *Share image …* when NIRUSHOT's review
opened the view with a screenshot). Choosing one never sends anything: it
opens a preview view that shows the target, the content, its size, how many
messages it becomes and the start of the text. **Send to Discord · NAME**
posts exactly what the preview showed; **Cancel** goes back to Share. The
"Sent to Discord" notification has **Undo** for 5 minutes. The launcher only
ever sees webhook names, never their URLs. With an older NIRUSHARE the
Discord rows simply do not appear.

**Inputs of a multichannel interface.** With NIRUCLIP 0.7.0 or newer, the
Capture view (`--clip`) shows *Mic inputs* when an audio interface with more
than two channels is connected (a Behringer UMC1820 has 18); without one the
view is unchanged. Enter opens a picker with *All inputs*, every input alone
as mono and the pairs 1+2, 3+4 and so on as stereo. The choice is remembered
per interface (in `~/.local/state/nirulauncher/clip-inputs.tsv`, not in
NIRUCLIP's config) and shown on the row, and the recording rows then start
NIRUCLIP with `--mic-channels`. If the interface is not the microphone
NIRUCLIP would use (the system default or `mic =` in its config), the picker
also has *Not used*, and choosing inputs records from the interface. A profile
on the interface gets the same inputs unless it sets `mic_channels` itself.

**Keybinding cheat sheet (`Super+/`).** Every key in effect, from
`niructl keys --json` (NIRUWM 0.18 or newer): NIRUWM's bindings, including
your own `[[keys]]` with their optional `description`, and the keys other
programs register in `~/.local/share/niru/keys.d` (see NIRUWM's
KEYBINDINGS.md). The list is grouped; type words (`scratchpad`) or a key
(`super+t`, `ctrl alt space`) to search. **Enter** runs the selected binding
as if the key were pressed (`niructl keys run`), or the command a registered
program gave for its key. **Ctrl+R**, then a key combination, shows what it
does or that it is free. A key two programs claim is marked *conflict*; the
footer names the other one. With an older NIRUWM the view shows the plain list
as before.

**Emoji and symbols (`Super+.`).** About 1 900 emoji (Unicode 16.0) and 85
text symbols (©, ®, ™, arrows, °, ±, ×, currency signs, typographic quotes,
dashes, no-break space), with English and Swedish names and keywords from
Unicode CLDR, compiled into the program. Recently used ones come first.

- **Enter** pastes into the window you were typing in, then gives the
  clipboard back as it was (every format it held, images too). Terminals get
  Ctrl+Shift+V, xterm-like terminals Shift+Insert. If nothing takes the paste,
  the emoji stays on the clipboard.
- **Shift+Enter** only copies.
- **Tab** / **Shift+Tab** cycle the skin tone of the emoji that have one; the
  choice is remembered.
- In the unified view (`Super+Shift+P`), `:heart` shows the best eight matches.

Color emoji are drawn from Noto Color Emoji's bitmaps, scaled once per row
size; the font is only read when the first emoji row is shown.

**Colors.** `--colors` (or *Colors* in NIRU Actions) lists the last ten colors
NIRUSHOT picked, newest first, with a swatch; Enter copies the hex value.
*Pick color* runs `nirushot pick` (also `Super+Ctrl+C`).

**Demos.** `--demos`, *Demos* in NIRU Actions or NIRUX Settings, or the word
`demos` lists the demos NIRUDEMO has, read from `nirudemo --list` each time
the view opens, so new demos appear without a launcher update. Each row shows
the title, the length as m:ss and what the demo shows. Enter closes the
launcher and runs `nirudemo NUMBER`; Escape or any key ends the demo. The
word `demo` (also `nirudemo`, `play demo`, `spela demo`) offers *Play demo*,
which runs `nirudemo` with its default demo. If NIRUDEMO is missing, fails or
does not answer within 1.5 seconds, the view shows one row saying it is not
installed; run `nirux update`.

**Manual.** `Super+Shift+F1`, `--manual`, *Manual* in NIRU Actions, or the phrase `manual`,
`help` or `hjälp` lists the chapters and their headings of the NIRUX manual
installed with the release (the directory `nirux manual --path` prints).
Typing searches the headings and the text under them. Enter runs
`nirux manual CHAPTER#ANCHOR`, which opens the chapter at that heading
(NIRUNOTE when installed). Without an installed manual the view says so and
points to `nirux update`.

**File search.** `Super+O`, `--files`, *Find files* in NIRU Actions, or `/`
followed by a name in the unified view (`Super+Shift+P`, also `Super+P` and
`Super+A`): `/ faktura` or `/faktura 2024`.

- Every row shows the NIRUX icon for its kind (NIRUICONS: folder, PDF,
  document, picture, music, code and so on) in the theme's colours, the
  same icons as in NIRUFM.
- An empty field (or a lone `/`) lists recently used files
  (`~/.local/share/recently-used.xbel`), newest first, marked ↺. While
  typing, recent files that match come first, then the best matches.
- Words match in any order, in the file name or its folders, ignoring case
  and diacritics (`faktura aao` finds `faktura-åäö.pdf`); a word in the file
  name ranks above one in a folder name. Rows show the kind (PDF, Image,
  Folder, …), the name and the folder (`~/Fakturor`).
- **Enter** opens with `xdg-open`, **Ctrl+Enter** opens the containing
  folder, **Shift+Enter** or **Ctrl+C** copies the path.
- Searched: the home folder, without hidden files and folders, and without
  `.cache`, the trash, `.git`, `node_modules`, `target`, `__pycache__`,
  `.venv` and similar (see `[files]` below).
- Backends, in the order `auto` tries them: `plocate` (or mlocate's
  `locate`) when its database covers the home folder, `fd`/`fdfind`, then a
  built-in walk that lists the home folder once per open (at most 250 000
  entries or 8 seconds) and searches that list in memory. Every search runs in
  the background and is cancelled by the next key; it stops after 1.5 seconds
  and shows what it found. The footer names the backend and the time. A
  `locate` database only knows files from its last `updatedb` run.

The complete behaviour of every view (actions catalogue, intent phrases,
Wi-Fi, wired networking, web search, sound and settings) is described in
[docs/GUIDE.md](docs/GUIDE.md).

## Configuration

Launcher settings live in `~/.config/nirulauncher/config.toml`; start from
[config.example.toml](config.example.toml). Colours and font come from the
NIRUWM theme in `~/.config/niruwm/config.toml`.

```toml
width = 640
max_rows = 12
row_height = 26
padding = 12
font_size = 15.0
terminal = ["kitty"]          # for Terminal=true applications
# browser = ["brave"]         # else NIRUWM's browser, $BROWSER, xdg-open
favorites = ["firefox", "kitty"]
rank_by_usage = true

[search]
default = "duckduckgo"
order = ["duckduckgo", "github", "archwiki", "wikipedia"]

[[search.sources]]
id = "searx"
label = "SearXNG (home)"
url = "https://searx.example/search?q={query}"
alias = "sx"

[panel]                       # NIRUPANEL; every key is optional
modules = ["apps", "today", "system", "updates", "media", "clipboard",
           "notifications", "computers", "toggles", "power", "keys"]
app_rows = 2                  # rows of apps, 1 to 4
search = ["apps", "keys", "settings", "computers", "manual", "files"]

[panel.computers]             # the computers module; every key is optional
# hosts = ["othala", "nirumac"]   # these, in this order (default: your own)
# hide = ["homeassistant"]        # never these
rows = 2                      # rows of computers, 1 to 4

[files]                       # file search; every key is optional
enabled = true
roots = ["~"]
backend = "auto"              # auto, plocate, locate, fd, builtin
max_results = 50
show_hidden = false
# locate_db = "~/.cache/files.db"  # plocate/locate -d: a database you built
# exclude = [".cache", ".local/share/Trash", ".git", "node_modules", "target"]
```

**NIRUPANEL.** `modules` lists what the panel shows, in order: `apps`
(search and the apps you use most, with their icons), `today` (date, week,
weather, warnings and today's events from `nirutoday --brief`), `system`
(CPU, memory, disk, temperature, battery, uptime), `updates` (NIRUX and system
packages, as NIRUBAR counted them), `media` (what NIRUAMP plays, with
previous, play or pause and next), `clipboard` (the newest clipboard entries
from NIRUCLIPBOARD; a click copies one back, a click on the title opens the
clipboard view), `notifications` (what NIRUNOTIFY showed since it started,
newest first, and whether do not disturb is on), `computers` (your Tailscale
computers), `toggles`, `power` (log out, restart and shut down ask once more)
and `keys` (the search also finds key bindings). A configured list without a
module leaves it out, so add `clipboard`, `notifications`, `computers` and
`keys` to an older list to get them. Six cards sit in two even rows (three
and three) where four fit in one. Type to search, Enter opens what has the
focus, Tab and the arrows move, Esc clears the search or closes, and
`Super+Space` again closes it. Everything is
read locally; slow sources are read in the background, so the panel shows at
once. Icons are drawn from the icon themes (PNG and SVG) once and kept in
`~/.cache/nirulauncher/icons/`; an app without one gets a letter tile. Text
that is too long for its place wraps between words onto a second or third
line, and ends in "…" only when even that is not enough.

*Computers.* When the panel opens it asks the local Tailscale daemon once
(`tailscale status --json`, at most 1.5 seconds, never at login and never
when `tailscale` is not installed). It shows this computer and the computers
of the same Tailscale user: the name, online in the theme's success colour or
offline muted, the system, "this computer", how long ago an offline one was
seen, and whether an online one is reached directly, through a relay, or is
your exit node. `[panel.computers] hosts` picks computers and their order,
`hide` leaves some out, `rows` sets the rows. On a computer, Enter or a click
opens `ssh NAME` in your terminal (there you type a password, nothing runs
in the background), Shift+Enter or a middle click opens `sftp://NAME/` with
`xdg-open`, Ctrl+C or a right click copies its Tailscale address, and
Ctrl+Shift+C its name.

*Search.* The field at the top searches everything at once. The apps that
match stay in the tiles at the top; below them, in the place of the cards and
the computers, the rest shows in groups with a title and a count: key
bindings, settings and actions, computers and manual topics on the left,
files on the right. `[panel] search` chooses the groups (`apps`, `keys`,
`settings`, `computers`, `manual`, `files`; all by default, `[]` finds apps
only); key bindings and computers also need their modules. Nothing is read
before the first letter: then the key bindings, the launcher's settings and
actions (the Actions view's own rows, only those the panel can open) and the
manual's chapters and headings (`nirux manual --path`) are read once on
workers and kept while the panel is open. Files are the Files view's search
(`[files]`: plocate or locate, fd, or the built-in walker, recently used
files first) from two letters on, on a worker that a newer letter cancels,
with a time limit and at most `[files] max_results` rows; they fill in their
column when they come, and the column's last line says how many and how they
were found. Words match in any order, without regard to case or accents,
and every group is ranked the way the launcher ranks it. Up and Down move
through a group and on to the next, Left and Right cross to the other
column, and a click chooses. Enter opens a setting's view or runs its
action, opens a manual topic in `nirux manual`, and opens a file;
Shift+Enter or a middle click opens a file's folder, Ctrl+C or a right click
copies its path. Without cards or computers the results get room of their
own below the apps. Enter when nothing matches searches the launcher.

*Key bindings.* The key bindings in effect come from `niructl keys --json`
(NIRUWM's table and the keys other programs register). A combination such as
`super+t` finds its key. They show with the keys on the left and what they do
beside them. Enter or a click runs one through `niructl keys run`, as if the
key were pressed; one that ends the session, sleeps, or closes or kills a
window asks once more. A row that cannot be run is shown only. `Super+/`
still lists them all.

`{query}` is replaced by the percent-encoded phrase; only `http` and `https`
addresses are opened. `enabled = false` on a built-in id turns that engine off.
`exclude` replaces the built-in list of skipped names (a name such as
`node_modules` or `*.o`, or a path below a root such as `.local/share/Trash`);
the built-in list is in [config.example.toml](config.example.toml).
Set `NIRU_UI_SCALE` (0.75 to 2.5) to override HiDPI detection, or `1` to disable
it. Check a file with `nirulauncher --check-config`.

## Files and paths

| Path | Purpose |
|---|---|
| `~/.config/nirulauncher/config.toml` | Launcher settings |
| `~/.local/state/nirulauncher/usage.tsv` | Launch history (last 500 launches) |
| `~/.local/state/nirulauncher/emoji-recent.txt`, `emoji-tone` | Recent emoji and the chosen skin tone |
| `~/.local/state/nirushot/colors.json` | Picked colors (written by NIRUSHOT, read here) |
| `~/.local/share/recently-used.xbel` | Recently used files (written by GTK and other programs, read here) |
| `~/.config/niruwm/config.toml` | Theme, font and browser fallback |
| `~/.local/bin/nirulauncher` | Program |

## Troubleshooting

- **A settings view says "unavailable".** The provider is missing or too old
  (for example `niructl`, `nmcli` or an older NIRUX); the launcher never
  pretends an action succeeded.
- **Wi-Fi cannot connect through iwd or ConnMan.** They are detected but not
  controlled; use NetworkManager or `wpa_supplicant`.
- **Text is tiny or huge.** Set `NIRU_UI_SCALE`.
- **Emoji are names without pictures.** Install Noto Color Emoji
  (`fonts-noto-color-emoji`, `noto-fonts-emoji`); `NIRU_EMOJI_FONT=/path` points
  at another CBDT font.
- **An emoji was not pasted.** Some programs ignore synthetic keys; the emoji
  is then left on the clipboard for Ctrl+V. A clipboard history may record the
  emoji for a moment while it is pasted.
- **File search misses a new file.** With `plocate`/`locate` the database is
  updated by `updatedb` (usually daily); set `backend = "fd"` in `[files]` to
  search the disk directly.
- **plocate is installed but not used.** It is only used when its database
  knows the roots. Without root you can build your own and point at it:
  `updatedb.plocate -o ~/.cache/files.db -U ~ -l no`, then
  `locate_db = "~/.cache/files.db"` in `[files]`.
- **A web search engine opens the wrong browser.** Set `browser` in the
  launcher config.

## Uninstall

With NIRUX, use `nirux uninstall`. A standalone install is removed with:

```sh
./install.sh --uninstall
```

Configuration in `~/.config/nirulauncher` is kept.

## Building from source

```sh
cargo build --release --locked
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test -- --test-threads=1
sh tests/ui-smoke.sh target/release/nirulauncher
sh tests/theme-colors.sh target/release/nirulauncher
sh tests/first-paint.sh target/release/nirulauncher   # 150 ms first paint, memoized providers
sh tests/event-sounds.sh target/release/nirulauncher  # Sound view through a fake nirux
sh tests/files.sh target/release/nirulauncher         # file search, every backend
sh tests/dmenu.sh target/release/nirulauncher         # --dmenu end to end
sh tests/keys.sh target/release/nirulauncher          # the suite's standard keys
sh tests/golden.sh target/release/nirulauncher OUT    # golden images, four themes
sh tests/overview.sh target/release/nirulauncher      # Super+E overview, Scroll strips
sh tests/real-niruwm.sh target/release/nirulauncher ../niruwm/target/release  # Modes against a real NIRUWM
cargo build --release --example first_frame
sh tests/first-frame.sh target/release/nirulauncher target/release/examples/first_frame
```

The Xvfb tests take the display number as `XVFB_DISPLAY` (or a second
argument for the newer ones), so several can run side by side.

## Status, disclaimer and how it's made

**Status: beta.** I use the launcher dozens of times a day; the application,
window and search views are solid, while some settings views depend on
providers that are not available everywhere.

NIRUX and every niru* project are made by me, Nicklas Rudolfsson
([@nirucon](https://github.com/nirucon)), for me. They are tailored to my own
needs, preferences and workflows, on my own machines. If they fit yours too,
that's a nice bonus.

- **Free and open source.** Anyone is free to use, study, change and share
  it under the [MIT License](LICENSE).
- **No guarantees.** There is no warranty of any kind. Use it at your own
  risk, read what you install and keep backups of anything that matters.
- **How it's made.** Some of these projects I built from scratch by hand. In
  more recent releases I have used Claude, Anthropic's AI, to do much of the
  heavy lifting under my direction: I decide what to build and how it should
  behave, and I test it on my own machines. It saves me a lot of time, and
  the result is quite OK.
- **Alpha, beta, dev, and maybe forever.** Most things here are alpha, beta
  or dev, and may stay that way. Maybe one day there will be a real stable
  release, but given how fast development moves, and how I am as a person,
  maybe never :)

| Label | Meaning |
|---|---|
| dev | Under active construction; may not build, install or work yet. |
| alpha | Works on my machines, but incomplete or rough; expect breaking changes. |
| beta | In daily use on my machines and mostly complete; rough edges remain. |

## License

MIT License, see [LICENSE](LICENSE). Copyright (c) 2026 Nicklas Rudolfsson.

The emoji names and keywords in `data/emoji.tsv` come from Unicode
emoji-test.txt 16.0 and CLDR 46 annotations, © Unicode, Inc., under the
Unicode License v3 ([data/LICENSE-UNICODE.txt](data/LICENSE-UNICODE.txt));
`tools/gen-emoji.py` rebuilds the file.

# Changelog

## 0.36.0 (2026-12-20)

### Added

- Share view, for NIRU Share 0.5 (LocalSend): one row per LocalSend device
  nearby (phones and computers with LocalSend open) that sends the clipboard,
  or the pending screenshot or recording, to it; a row that turns receiving
  with LocalSend on or off and says under which name and into which folder.
  Opening the view lets NIRU Share announce itself, so a phone with LocalSend
  open shows up the next time. Received LocalSend items say so, and a
  transfer of several files opens its folder.

## 0.35.0 (2026-12-20)

### Added

- Capture view (`--clip`), for NIRUCLIP 0.16: *Sound only* (a podcast from
  the microphone), *Tutorial* (shortcuts and clicks shown, a copy that zooms
  to the clicks), *Draw on screen*, *Replay buffer on/off*, *Save replay*,
  *Video tools* and *Video editor*. The built-in `podcast` and `tutorial`
  profiles appear with the other profiles.

## 0.34.0 (2026-12-16)

### Added

- Screensaver view: rows for the `ready` scene (NIRUSCREENSAVER 0.32):
  its colours (theme, classic, amber, green, mono), border (wide, narrow,
  off) and CRT (subtle, strong, off) step with Enter; the logo, the time
  away and the real figures toggle. A "Follow the lock" row toggles
  `follow_lock`. The rows appear only when the installed NIRUSCREENSAVER
  lists the settings; the scene itself comes from its list.

## 0.33.0 (2026-12-16)

### Added

- **Screensaver view: afkclock rows.** With NIRUSCREENSAVER 0.31 the view
  lists the new `afkclock` scene (from `niruscreensaver --list`, as every
  scene) and two settings: *afkclock style* (Enter steps through vfd,
  amber, flip and accent) and *afkclock time away* (on or off). An older
  NIRUSCREENSAVER lists neither and the view is as before.

## 0.32.0 (2026-12-14)

### Added

- **Battery timers in Idle and lock**: *Screen saver after (battery)*, *Lock
  after screen saver (battery)* and *Display off after lock (battery)* from
  `niructl timing show` (NIRUWM 0.48); Enter changes them with `niructl
  timing set`. An older NIRUWM, which has no battery timers, shows the three
  rows as before.

## 0.31.1 (2026-12-13)

### Fixed

- The Strict focus row named the wrong key: Super+Ctrl+Escape ends it
  (Super+Shift+Escape suspends).

## 0.31.0 (2026-12-13)

### Added

- **The new work modes in the Modes view.** It reads the 0.15.24 mode list
  (Default, Meeting, Focus, Strict focus, Studio, Evening, Present, Game and
  custom modes, shown under *Your modes*) with each mode's Nirufont icon
  from the list's `nirufont` field (Solid for the active one). Enter on the
  active mode or on Default runs `niructl mode default`. Focus and Strict
  focus offer 25 minutes first; a mode's configured timer (`minutes`) wins.
- **Save current as this computer's default**: a row in the Modes view that
  asks for a second Enter, then runs `niructl mode baseline save`.
- **Modes in the main search**: typing "meeting", "focus", "strict" or
  "evening" offers *Meeting mode*, *Focus mode* (25 min), *Strict focus*
  (25 min) or *Evening mode*; "default mode" returns to the normal state.

### Compatibility

- An older NIRUWM (whose list starts with `normal`) keeps working: Enter
  ends a mode with `niructl mode clear`, and there is no baseline row.

## 0.30.0 (2026-12-12)

### Changed

- **Nirufont Mono is the launcher's font.** The font comes from the suite's
  pattern (`nirukit::look::MONO_PATTERN`: Nirufont Mono, JetBrainsMono Nerd
  Font, JetBrains Mono, DejaVu Sans Mono), so the old fonts remain the
  fallback on a computer without Nirufont; `font_path` still wins. The
  launcher, NIRUPANEL and the dmenu mode stay monospaced (their grid is the
  font's cell), so Nirufont Mono, not Sans, is used throughout.
- **View icons.** With Nirufont the title line of every view starts with its
  Nirufont icon (view-apps, view-windows, view-web, view-wifi, view-power,
  ...; the actions catalogue's sub-views by their title). Without Nirufont
  the title line is as before. The check is two glyph lookups in the font
  already loaded: no font search on the path that opens the window.
- **Modes view icons** from Nirufont (mode-normal, mode-focus, ...; Solid for
  the active mode) when an installed font has them; else NIRUWM's own glyph
  as before, or the name alone.
- NIRUKIT 0.11.0 (was 0.7.0).
## 0.29.2 (2026-12-09)

### Fixed

- **Flaky tests under load.** `the_walker_and_fd_skip_the_same_things`
  started `fd` by name while the demos tests pointed PATH at a sandbox, so
  under parallel load it sometimes could not start `fd`; it now holds the
  test environment lock, and its time bound for `fd` is only a guard
  against a hang. `a_query_runs_once_until_forgotten` holds the same lock,
  so a `forget()` from a sandboxed test can no longer fall between its
  threads. No change to the launcher itself.

## 0.29.1 (2026-12-09)

### Fixed

- **Modes view icons drawn as boxes** on a host without a Nerd Font that
  has NIRUWM's mode glyphs: a row shows the mode's icon only when an
  installed font has it (fontconfig, asked once per glyph), else just the
  name.
- Remote view: "monitor N" passes `--monitor N-1` (NIRUREMOTE counts
  monitors from 0).

## 0.29.0 (2026-12-09)

Works with NIRUREMOTE 0.3 (`niruremote connections --json`, `peers
[--refresh] --json`, `connect TARGET [--kind screen|desktop] [--monitor N|all]
[--protocol rdp|vnc|ssh]`, `connections add|edit|remove`). NIRUREMOTE 0.2's
`peers --json` is read too. No key binding changes.

### Added

- **Remote view** (`nirulauncher --remote`, NIRU Actions: "Remote", and
  "Remote desktop…" at the top of the Tailscale view when NIRUREMOTE is
  installed): the saved connections grouped by their group, then the
  tailnet's machines ordered by the state NIRUREMOTE reports (ready, locked,
  RDP/VNC, no session, update needed, not installed, SSH denied, Wayland,
  offline with when it was last seen) and the kinds each offers (my screen,
  own desktop, RDP, VNC, SSH). The view never infers readiness itself.
- Enter connects with the row's default kind (a locked screen still connects:
  NIRULOCK shows and nothing is unlocked; a machine without a session gets an
  own desktop; an offline or not-ready machine opens its choices instead).
  Ctrl+Enter, Shift+Enter or Right opens the choices: my screen, each monitor
  or all, own desktop, RDP, VNC, SSH, Edit…, Remove (a second Enter
  confirms), Save as a connection… and Copy the address. Esc goes back.
- Add and edit is a short form in the query line (name, group, target,
  protocol and kind with Tab, user, password). The password is masked, held
  in memory only and given to `niruremote connections add|edit …
  --password-stdin` on standard input; NIRUREMOTE keeps it in the login
  keyring. Targets that could read as an option or a shell word are refused.
- The rows of the last open are cached (`~/.cache/nirulauncher/remote.json`,
  0600, names and states only) and painted at once; NIRUREMOTE's lists
  replace them, then `peers --refresh --json` checks the tailnet in the
  background (Ctrl+R again). Typing filters.
- Tests: six unit tests, `tests/remote.sh` (Xvfb, fake NIRUREMOTE, or
  `REAL_NIRUREMOTE=` for the read-only part) and two golden images per theme
  (`remote`, `remote-menu`); the 52 earlier golden images are unchanged.

## 0.28.0 (2026-12-09)

Works with the NIRUWM of NIRUX 0.15.0 (`niructl mode list --json`, `niructl
mode set NAME [--minutes N]`, `niructl mode clear`, the `scroll` strip of
each workspace in the overview's `state.json`) and with NIRULAYOUT. With an
older NIRUWM the Modes view says the window manager has no mode list yet and
the overview draws every workspace as before. No key binding changes.

### Added

- **Modes view** (`nirulauncher --modes`, NIRU Actions and NIRUX Settings:
  "Modes"): every mode of NIRUWM's mode engine (normal, focus, meeting,
  present, studio, game) with its icon, label and description, the active
  one first under "Active now". Enter turns a mode on; Enter on the active
  one (or on Normal) ends it with `niructl mode clear`. A mode that takes
  minutes (focus, meeting, present and game in NIRUWM 0.43) has a timer
  row below: Enter steps it through no timer,
  25, 50 and 90 min, and the next time that mode is turned on here it gets
  `--minutes N`. The list is read when the view opens and again after each
  change; nothing polls. When niructl is missing or fails, one row says
  why.
- **Layouts** in NIRU Actions starts NIRULAYOUT (`nirulayout`), which shows
  every window layout as a live picture of the current workspace.
- **Scroll workspaces in the overview** (Super+E): a workspace in NIRUWM's
  Scroll layout is drawn as its whole strip of columns scaled to the card.
  The picture sits where the screen is on the strip, and every column off
  screen (NIRUWM unmaps those, so the picture cannot show them) is a framed
  placeholder with its window's class and, when there is room, its title.
  A strip that fits on the screen, and every other layout, draws as before;
  nothing extra is done for those cards.

### Fixed

- Typing a mode's name in the Modes view picks the mode, not its timer row.
  NIRUWM puts an icon before every label and gives four modes a timer, so
  "Meeting" and Enter stepped the meeting timer instead of turning the mode
  on. Mode rows now come before timer rows; "focus timer" still finds the
  timer.

### Tests

- `tests/ui-smoke.sh` sets and clears a mode through a stand-in `niructl`.
- `tests/golden.sh` has the Modes view in every theme, from a stand-in
  mode list.
- `tests/overview.sh` has two Scroll workspaces in its hand-made state (a
  thumbnail with three columns off screen, and one without a thumbnail) and
  checks that their pictures and strips are drawn; unit tests cover the
  strip geometry and a state with a broken or missing `scroll`.
- New `tests/real-niruwm.sh BIN NIRUWM_RELEASE_DIR`: a real NIRUWM in a
  private Xvfb with its own HOME, the buses off and stand-ins for the
  programs a mode changes the machine with. It checks the shape of
  `niructl mode list --json` and `niructl layouts --json`, turns every mode
  on from the Modes view and sees it in `niructl subscribe`, ends one, sets
  a timer, runs the older `niructl mode focus|presentation|stop` the Actions
  rows use, and starts NIRULAYOUT from the Layouts row. Skipped without a
  NIRUWM build (CI).

## 0.27.0 (2026-12-08)

Needs NIRUKIT 0.7.0 (`nirukit::search`). Works best with the
NIRUSETTINGS that has `--show ID` and the NIRUNOTIFY that has `--center`
(NIRUX phase 8a). No key binding changes.

### Added

- **NIRUPANEL is the complete search.** Besides apps, key bindings, the
  launcher's settings and actions, computers, the manual and files, the
  search field now finds open windows (Enter switches to one), every
  NIRUSETTINGS setting and list, read from its schema files (Enter opens
  `nirusettings --show ID` at that setting; Ctrl+C copies the id), the
  `nirux` and `niructl` commands of the manual's command reference (one
  without arguments asks once, then runs in a terminal that stays open;
  one with arguments is copied), clipboard entries (Enter copies one back)
  and notifications (Enter opens NIRUNOTIFY's notification centre, as does
  a click on the notifications card).
- **Top hit**: the best answer of every group, drawn first under the field
  and taken by Enter, in the one order across kinds the unified view and
  `--find` use.
- **Preview**: three lines under the results about the focused (or pointed
  at) result: what it is, a setting's current value (`nirusettings --get`,
  read once on a worker) and help, a file's size, age and first lines (text
  files, at most 4 KiB read), a window's program, a computer's address and
  system, a manual topic's text, a notification's body. The footer names
  what Enter and the other keys do on it.
- **Faster first results**: every search group is read on workers right
  after the first frame, not on the first letter, and ranked from search
  fields built once. `NIRUPANEL_DEBUG=1` prints the time from a key press to
  its frame (about 7 ms on othala with the real catalogue; the panel test
  fails above 30 ms in the median).
- **`nirulauncher --find QUERY`**: the merged search without a window,
  `--json`, `--kinds`, `--limit`, `--bench` (rows read and ranking time).
- The unified view (Super+Shift+P, `--actions`) also lists every
  NIRUSETTINGS setting and the manual's commands, and orders its rows while
  searching in the same one order across kinds (an app before a setting
  with an equally good match).
- `[panel] search` knows `windows`, `commands`, `clipboard` and
  `notifications`, all on by default. A list you wrote keeps exactly its
  groups.

### Changed

- Matching, ranking, launch frecency and highlighting moved to
  `nirukit::search`, shared with NIRUSETTINGS. The order of every view is
  unchanged (the ranking tests pass as before).

## 0.26.1 (2026-12-08)

- **Fix: the suite's own apps are back in the launcher.** Since NIRUX app
  generations, the entries of NIRUSETTINGS, NIRUNOTE, NIRUSYS, NIRUSTORE,
  NIRUTODAY, NIRUGAME, NIRUFLOW, NIRUSEC and the other suite apps in
  `~/.local/share/applications` are symlinks into NIRUX's current
  generation, and app discovery skipped every symlink (since 0.23.0, to
  avoid walking directory symlinks). A symlink to a `.desktop` file is now
  read like the file itself, with the ID from the link's name; a symlink
  to a directory is still never walked, and a dangling link is skipped.
- Tests: every test that starts helpers (Xvfb, dbus-daemon, dbus-monitor,
  fixtures) runs in a process group of its own (`tests/pgroup.sh`, with
  setsid). When the test ends, fails or is interrupted, whatever is still
  in that group is ended, so a run leaves no orphans behind. Only that
  group is signalled.
- The keys view (Super+/) lists **Binding modes** in its place in NIRUWM's
  order, after Floating windows: the key that enters a mode
  (Super+Alt+R, resize) and each mode's own keys ("Resize mode: H",
  "Resize mode: Escape"), read from `niructl keys --json` like every
  other NIRUWM key. They used to come last, after the apps' own groups.
  A mode's own keys are shown, not run (they only work inside the mode).
- Tests: `tests/golden.sh` presses F1 through XTest (`tests/presskey.py`),
  like the other tests, so the help images are of the help layer on
  Ubuntu's older xdotool too (it sends `key F1` as Alt+F1). The 48 golden
  images on othala are unchanged.

## 0.26.0 (2026-12-07)

Version 0.26.0. Needs NIRUKIT 0.6.0 (`nirukit::keys`); the branch builds
against it with `--config "patch.'https://github.com/nirucon/nirukit'.nirukit.path='...'"`
until NIRUKIT 0.6.0 is tagged and `Cargo.toml` points at it. Works with
the NIRULOCK and NIRUWM of 0.25.0's release.

### Added

- **`nirulauncher --dmenu`**, a drop-in for `dmenu` and `rofi -dmenu` in
  scripts: lines from standard input, the chosen line on standard output,
  status 1 on Escape. Prompt, rows, case, multi-select, password, index and
  rofi's `-format`, monitor by number or name, bottom placement, preselect
  by row or text, an initial filter, a message, no custom input,
  auto-select and NUL separators; Shift+Enter prints the typed text and
  Ctrl+Enter prints a line and stays open, as in dmenu. Matching is the
  launcher's (accents folded), with input order kept among equal matches.
  The README lists which dmenu and rofi options are supported, ignored and
  not supported. The window is the launcher's, and NIRULOCK closes it
  before it locks.
- **`nirudmenu`**, a link `install.sh` creates: the same as
  `nirulauncher --dmenu`.
- **Fast with huge input.** Standard input is streamed: the window does not
  wait for it, a long list fills in while you type, and a search of 100 000
  lines is split over the CPU cores. Start to first frame in a private Xvfb
  (DAMAGE-timed, median of 30 interleaved runs): 1.02 ms with 10 lines,
  1.18 ms with 100 000 lines from a file or a pipe, against 4.52 ms for the
  Apps view (4.51 ms in 0.25.0). A typed letter redraws 100 000 lines in
  about 8 ms (median of 7). A menu waiting on an open pipe makes no
  wakeups; 5.0 MB resident with 10 lines, 14.7 MB with 100 000.
- **The suite's standard keys** from `nirukit::keys`: `F1`, or `?` while the
  search field is empty, shows a help layer with the keys of the open view;
  Escape closes it before the window; Ctrl+Q and Ctrl+W quit; Ctrl+F returns
  to the search field. The existing keys are unchanged. `/` stays text (it
  starts a file search), and in the quick note, the OpenCode prompt and web
  search `?` is always text. NIRUPANEL, the overview and window hints quit
  on Ctrl+Q and Ctrl+W.
- Tests: `tests/dmenu.sh` (28 end-to-end checks), `tests/keys.sh`,
  `tests/golden.sh` (images in four themes), `tests/first-frame.sh` with
  `examples/first_frame.rs`, and the lock handoff of an open menu. The
  Xvfb tests take their display number from `XVFB_DISPLAY`.

### Changed

- A `?` typed into an empty search field opens the help layer instead of
  searching for `?`.
- Same look: the 24 golden images of the views that existed before (Apps
  empty and searching, Settings, Quick Settings, emoji, colors; four
  themes) are pixel for pixel those of 0.25.0. Binary 5.02 MB, +135 KB
  (+2.8 %).

## 0.25.0 (2026-12-07)

Needs nirux-ipc 0.2.0 and NIRUWM 0.40.0 (`nirudbus`).

### Changed

- **Corrected X11 names.** The launcher's single-instance selection and its
  messages are now `_NIRULAUNCHER_SELECTION`, `_NIRULAUNCHER_ACTIVATE` and
  `_NIRULAUNCHER_LOCK`, taken from the NIRUX registry (`nirux-ipc`). The
  window title and class (`NIRULANCHER`) are unchanged, so window rules and
  scripts that match them keep working.
- The studio and swallow toggle rows read `_NIRUWM_STUDIO` and
  `_NIRUWM_SWALLOW` through the same registry, interned once per run.
- **D-Bus without zbus.** Wi-Fi and wired control (NetworkManager, iwd,
  ConnMan) now use `nirudbus`, NIRUWM's small synchronous D-Bus client,
  instead of zbus and its async runtime. The iwd and ConnMan password
  agents are answered on the same connection while `Connect` waits, as
  before. `--wired-status` gives the same JSON as 0.24.0 against a real
  NetworkManager. The release binary is 4.88 MB instead of 6.69 MB (27 %
  smaller); zbus and 75 other crates leave Cargo.lock. Start to first
  map of the Apps view in a private Xvfb, 40 interleaved runs: 5.16 ms
  before, 4.94 ms after (median); `--wired-status` 5.1 ms to 3.6 ms.

### Deprecated

- The misspelt `_NIRULANCHER_SELECTION`, `_NIRULANCHER_ACTIVATE` and
  `_NIRULANCHER_LOCK` are still owned and honoured in this release, so an
  older NIRULOCK still closes the launcher before locking and an older
  launcher still brings this one forward. They will be removed in the
  release after 0.25.

## 0.24.0 (2026-12-07)

- **Built on NIRUKIT's theme and text layers.** The built-in palettes, the
  colour syntax and the configuration folder are `nirukit::theme`'s; the
  font, its symbol fallback and the glyph masks are `nirukit::text`'s. The
  launcher's own derived shades (surface, selection) and its X pixmap
  drawing are unchanged. Same look: of 45 golden images (13 launcher
  views and NIRUPANEL with a search, in three themes) the 39 of the
  launcher are pixel for pixel those of 0.23.0, and NIRUPANEL's 6 differ
  only in its live clock and SYSTEM card (under 0.015 % of the pixels, as
  much as two runs of 0.23.0 differ); the same with the JetBrainsMono Nerd
  Font as `font_path`.
- **Faster first frame.** The `fc-match` answer is kept in
  `~/.cache/nirulauncher` instead of asked at every start (twice: once to
  measure, once to draw), and the font file is memory-mapped instead of
  read whole. Start to first frame of the Apps view in a private Xvfb,
  40 interleaved runs each: 16 to 25 ms (by load) down to about 3 ms
  (median) with the font fontconfig finds, 3.2 ms to 1.5 ms with
  `font_path` set to a Nerd Font; NIRUPANEL 16 ms to 1.8 ms.
- Memory after settling: about the same with DejaVu Sans Mono (6.3 to
  6.4 MB); 8.4 MB to 6.6 MB with a 2.4 MB Nerd Font, whose pages are now
  only mapped as glyphs need them. Binary 6.68 MB, +9 KB (+0.1 %).
- Theme colours in `~/.config/niruwm/themes` and `appearance.toml` may
  also be written `"#rrggbb"`, as NIRUWM and the other apps read them.
- Rust 1.85 or newer is needed to build (NIRUKIT's minimum, Debian 13's
  rustc); the CI checks 1.85.

## 0.23.0 (2026-11-26)

- **One search for everything in NIRUPANEL.** The field at the top now
  searches apps, key bindings, settings and actions, computers, manual
  topics and files at once. The apps stay in the tiles at the top; the rest
  shows in groups with a title and a count where the cards and computers
  are: key bindings, settings and actions, computers and the manual on the
  left, files on the right. Every group reuses the launcher's own rows and
  ranking (the Actions view's settings and actions that the panel can open,
  `niructl keys --json`, the Manual view's chapters and headings, the Files
  view's search). Nothing is read before the first letter; each source is
  then read once on a worker. Files are searched from two letters on, on a
  worker that a newer letter cancels, with a time limit and a cap on rows,
  and fill in their column as they come, with how many and how they were
  found on its last line. Up and Down move through a group and on to the
  next, Left and Right cross the columns, Enter or a click opens (a
  setting's view or action, a manual topic in `nirux manual`, a file);
  Shift+Enter or a middle click opens a file's folder, Ctrl+C or a right
  click copies its path. Esc clears the search, then closes. Long names and
  descriptions wrap onto a second line, with what a row is beside its name
  when it fits.
- `[panel] search` chooses the groups: `apps`, `keys`, `settings`,
  `computers`, `manual` and `files` (all by default; `[]` finds apps only).
  Key bindings and computers also need their modules. Without cards or
  computers the results get room of their own below the apps.
- **Clipboard card** (module `clipboard`): the newest entries of
  NIRUCLIPBOARD's history (`~/.local/state/niru/clipboard.json`, read on a
  worker), each on up to two lines. A click or Enter copies one back with
  `niruclipboard copy`; a click on the title opens the clipboard view.
- **Notifications card** (module `notifications`): what NIRUNOTIFY showed
  since it started, newest first (its history is kept in memory, asked over
  its control socket on a worker), and whether do not disturb is on.
- Both cards are in the default modules. Six cards sit in two even rows
  (three and three) where four fit in one; a configured `modules` list
  without them leaves them out.
- The panel still opens at once: its first frame is drawn before any source
  is read (about 20 ms from start to first frame in a test X server, as in
  0.22).
- `install.sh` downloads 0.23.0 by default (it still said 0.11.0).

## 0.22.3 (2026-11-25)

- NIRUPANEL: a click on the SYSTEM card opens NIRUSYS, the NIRUX system
  monitor extra, when it is installed (otherwise the health report as
  before).

## 0.22.2 (2026-11-25)

- The same as 0.22.0, which GitHub failed to publish (0.22.1 was tagged
  with a stale Cargo.lock and never released).

## 0.22.0 (2026-11-25)

- **NIRUPANEL computers** (module `computers`): your Tailscale computers,
  read once when the panel opens from `tailscale status --json` on a worker
  (at most 1.5 seconds; nothing at login, nothing without Tailscale). This
  computer and the peers of the same user, online first: the name, online or
  offline in the theme's colours, the system, "this computer", when an
  offline one was last seen ("seen 2 h ago"), and direct, relay or exit node
  for the online ones. Enter or a click opens `ssh NAME` in the terminal,
  Shift+Enter or a middle click opens `sftp://NAME/` (`xdg-open`), Ctrl+C or
  a right click copies the Tailscale address, Ctrl+Shift+C the name.
  `[panel.computers] hosts`, `hide` and `rows` choose them.
- **Key bindings in the panel's search** (module `keys`): typing also finds
  the key bindings in effect (`niructl keys --json`, read on the first search
  and kept while the panel is open), words in any order, case and accents
  ignored. They show where the cards and computers are, the keys beside what
  they do. Enter runs one through `niructl keys run`; ending the session,
  sleeping and closing or killing a window ask once more.
- **Text wraps** in the panel: app names on two lines, the cards' lines on
  up to three, the computers on two, between words, with "…" only when that
  is not enough. A figure keeps its unit ("up 36 d 10 h"). The cards are a
  little taller so that the today card's lines all fit; before, its fifth
  line could reach the card's border.
- Enter while searching, when nothing matched and the focus was never
  moved, no longer presses the panel's first button (Open NIRUAMP, say): it
  searches the launcher, as the hint says.
- Arrow keys move by rows among the computers and the key bindings, as
  among the apps.
- `computers` and `keys` are in the default module list. A configured
  `modules` list without them leaves them out.

## 0.21.1 (2026-11-25)

The 0.21.0 tag was not released (its code was not formatted). Everything
below ships in 0.21.1.

## 0.21.0 (2026-11-25, not released)

- **NIRUPANEL** (`Super+Space`, `nirulauncher --panel`): a floating panel in
  the middle of the screen. A retro NIRUPANEL logo, the date, week and time,
  and a search over the apps with their icons (PNG and SVG from the icon
  themes, drawn once and cached; a letter tile when there is none). Modules,
  chosen and ordered in `[panel] modules`: today (weather, warnings, name day
  and today's events from NIRUTODAY), the system (CPU, memory, disk,
  temperature, battery, uptime), updates (NIRUX and system packages, with
  Update…), what NIRUAMP plays (previous, play or pause, next), quick
  switches (do not disturb, night light, Wi-Fi, Bluetooth) and power (lock,
  sleep, log out, restart, shut down; the last three ask once more). It opens
  at once and reads slow sources in the background; `Super+Space` again
  closes it. The launcher itself is unchanged.

## 0.19.0 (2026-11-22)

- **File search shows NIRUX icons.** Each row in file search starts with the
  icon for its kind from NIRUICONS (folder, Home, Documents and the other
  home folders, PDF, document, spreadsheet, slides, picture, audio, video,
  archive, code, web page, font, disc image, calendar, database), in the
  colours of the theme. They are the same icons as in NIRUFM. The icon
  replaces the kind before the name; recent files keep their ↺ mark.

## 0.18.0 (2026-11-21)

- **Demos view** (`--demos`, *Demos* in NIRU Actions and NIRUX Settings, or
  the words `demos`, `demoer`, `alla demos`): the fullscreen demos of
  NIRUDEMO, read from `nirudemo --list` with a 1.5 second limit, with title,
  length (m:ss) and description. Enter closes the launcher and plays the
  chosen demo with `nirudemo NUMBER`. New demos in NIRUDEMO show up without
  a launcher release. When NIRUDEMO is missing or `--list` fails, one row
  says it is not installed and points to `nirux update`.
- **Play demo**: typing `demo`, `nirudemo`, `play demo` or `spela demo` (and
  `demos`) offers *Play demo*, which runs `nirudemo` with its default demo.
- The Screensaver view needs no change for NIRUSCREENSAVER's new `demo`
  scene: its scenes come from `niruscreensaver --list`.

## 0.17.0 (2026-11-16)

- **Screensaver view** (`--screensaver`, also under NIRUX Settings): the
  scenes of NIRUSCREENSAVER 0.16 (clock, photos, dark, dark-sid and
  shuffle) with what each shows, the chosen one first with a Preview row
  that shows it on this monitor. Enter on another scene chooses it. Below:
  which scenes shuffle may pick, the clock layout and panel, the track line,
  seconds per photo, reduced motion and the photo folder. Each change goes
  through `niruscreensaver --set` and `--shuffle` into
  `~/.config/niruui/screensaver.toml` with its comments kept. Needs
  NIRUSCREENSAVER 0.16.

## 0.16.0 (2026-11-16)

- **Bar view** (`--bar`, also under NIRUX Settings): every bar module with
  what it shows, the ones on the bar first and in their order. Enter turns a
  module on or off and the selection stays on the row; Alt+Up and Alt+Down
  move a module. Below them: position, icons, window title, date, time, tray,
  panels, and a row that puts the NIRUX default list back. Each change goes
  through NIRUBAR 0.29 (`nirubar --modules`, `--set`) into the configuration
  file with its comments kept, and the bar reloads at once. Needs NIRUBAR 0.29.

## 0.15.0 (2026-11-14)

- **Open NIRUIO** from the Sound view (`--sound`) and the actions view: the
  new NIRUX sound tool with every output, input, program and camera, what
  WirePlumber remembers, and a sound doctor. It opens as its own floating
  window (`niruio --window`, also Super+Shift+A in NIRUWM). The row is there
  even when PipeWire does not answer, because the doctor explains why.

## 0.14.0 (2026-11-12)

- **Workspace overview** (`--overview`, Super+E in NIRUWM): one card
  per tag on every monitor, with the thumbnail NIRUWM saved, the tag number
  and the window titles. Number keys pick a tag on the focused monitor,
  arrows, Tab, Home and End move, Enter or a click goes there through
  `niructl do goto`, Escape or a click outside closes. Missing pictures show
  a plain card; a missing or newer `state.json` shows a short message.
  `--overview` no longer opens the window switcher; use `--windows`.
- **`--apps --query TEXT --launch-best`** for NIRUDICTATE's voice commands:
  starts the app the text clearly means (`launched<TAB>Name`) or opens the
  Apps view with the text typed (`shown`). The rule is in the README.
  `--apps --query TEXT` alone opens the Apps view with the text typed.
- **`--note --stdin`** saves standard input to the inbox like the quick
  note, without a window, and prints the inbox path; an empty note exits 1.

## 0.13.1 (2026-11-12)

- The window jump labels show their letters. The drawing was never sent to
  the X server, so the labels stayed plain boxes.

## 0.13.0 (2026-11-12)

- **Window jump** (`--hints`, Ctrl+Alt+W in NIRUWM 0.25.2): every visible
  window on every screen gets a label; typing it focuses that window and
  moves the pointer there. Letters (home row first) or numbers with
  `[hints] style`. Labels never share a prefix, so there is no waiting.
- **Quick note** (`--note`, Super+Shift+N): one line, added to the inbox
  file (`[note] file`, `~/Notes/inbox.md`) with the time. The rows below
  choose whether it also goes to a Discord webhook or a trusted device
  through NIRUSHARE.
- **Quick Settings: battery charge limit.** *Charge to 100 % once* or *Back
  to the charge limit*, or why this laptop has no limit (NIRUWM 0.25.2
  `niructl battery`).

## 0.12.1 (2026-11-12)

0.12.0 was tagged but not released (formatting check); 0.12.1 is the same with the code formatted.

- **Settings history in NIRU Actions** (`Super+A`, Appearance): *Undo the
  last settings change* (asks first, runs `niructl config undo`), *Settings
  history* and *Settings that differ from the defaults* (in a terminal that
  stays open). Needs NIRUWM 0.25.1.
- *Reset bar configuration* now only runs `nirubar --reset-config`, which
  keeps the old file in the settings history and reloads the bars itself.
- Tests that change `HOME` or the XDG folders share one lock, and the manual
  tests use a folder each; they no longer fail now and then when run in
  parallel.

## 0.11.0 (2026-11-10)

- **Microphone inputs of a multichannel interface** in the Capture view
  (`--clip`), for NIRUCLIP 0.7.0 and newer. When `niruclip --list-mics --json`
  reports a source with more than two channels (a Behringer UMC1820 has 18),
  a row *Mic inputs · CHOICE* appears for it. Enter opens a picker: all
  inputs, each input alone as mono, or the adjacent pairs 1+2, 3+4 and so on
  as stereo. When the interface is not the microphone NIRUCLIP would use,
  the picker also offers *Not used*, and choosing inputs records from the
  interface (`--mic NAME`). The choice is remembered per source in
  `~/.local/state/nirulauncher/clip-inputs.tsv`, never in NIRUCLIP's config.
- The recording rows (full screen, region, webcam, camera corners) then pass
  `--mic-channels N`, `N,M` or `all`. A profile gets `--mic-channels` when its
  microphone is the interface and it does not set `mic_channels` itself; its
  row shows the inputs. Profiles with desktop audio or no audio are unchanged.
- The microphones are read in the worker that already reads the profiles, so
  the view paints at once. Enter on a recording row before they are read
  waits for them, but only after a choice has been made.
- Without a multichannel source, or with an older NIRUCLIP, the view is
  exactly as before.

## 0.10.0 (2026-11-09)

- **Manual view.** `nirulauncher --manual`, *Manual* in NIRU Actions and the
  intent phrases `manual`, `help`, `hjälp`, `handbok`, `läs manualen` list the
  chapters and headings of the NIRUX manual installed with the release (from
  `nirux manual --path`). Typing searches headings and the text under them;
  Enter runs `nirux manual CHAPTER#ANCHOR`, which opens the chapter at that
  heading. Without an installed manual (NIRUX 0.12.245 and older) the view
  shows one row saying so.

## 0.9.0 (2026-11-09)

- **Locks from the launcher are manual locks.** *Lock screen* in Quick
  Settings, the *lock* intent and NIRU Actions run `niructl lock --manual`.
  NIRULOCK 0.25 plays its optional pause music only for a manual lock, and a
  plain `niructl lock` without a terminal (as the launcher starts it) now
  counts as a script's lock and stays silent. An older NIRUWM ignores the
  option and locks as before.

## 0.8.0 (2026-11-09)

- **Studio mode toggle** for NIRUWM 0.20's studio (DAW) mode: Quick Settings
  and NIRU Actions (*System*) show *Studio mode: on/off*, read from the root
  property `_NIRUWM_STUDIO`, and Enter runs `niructl studio toggle`. With an
  older NIRUWM the row reads *unavailable* with a note and does nothing.
- Intent phrases `studio mode`, `toggle studio mode`, `daw mode`,
  `recording mode`, `studioläge`, `inspelningsläge` (and the forms without
  diacritics). A bare `studio` stays an ordinary search (OBS Studio,
  Android Studio).

## 0.7.0 (2026-11-09)

- **Window swallowing toggle.** Quick Settings and NIRU Actions (*System*)
  show *Window swallowing: on/off*, read from NIRUWM's `_NIRUWM_SWALLOW` root
  property without starting a process (`--list-actions` asks
  `niructl swallow status`); Enter runs `niructl swallow toggle`. With a
  NIRUWM older than 0.19 the row reads *unavailable* with a note and does
  nothing. Intent phrases: `window swallowing`, `swallow`,
  `fönstersväljning`, `svälj fönster`.
- **File search hint:** "/ for files" is no longer shown in the apps and
  actions hints when `[files] enabled = false` (the `/` prefix already stayed
  ordinary text then; a test now covers it). `--files` while turned off says
  so in its hint.
- **New optional `[files] locate_db`:** search a plocate/locate database you
  built yourself (`-d`), e.g. `updatedb.plocate -o ~/.cache/files.db -U ~ -l no`
  without root. A configured database that is missing is reported and the
  next backend is used, never the system database in its place.
- **Fix:** a search root whose path contains `[`, `*` or `?` (`~/Musik [2024]`)
  was never found in a locate database, because locate treats such a plain
  pattern as a whole-path glob, so the launcher fell back to fd. The coverage
  check now uses an anchored regex for such roots.
- **Verified with the real plocate 1.1.23** (Debian trixie package, unpacked
  without root) and a user database from `updatedb.plocate -U HOME -l no`:
  `-d`, `-0`, `-i`, `-l N`, `--regex` with several ANDed patterns, the
  accent-alternation patterns (`faktura aao` finds `faktura-åäö.pdf`,
  `lat ett rpp` finds `Låt ett.RPP`), regex characters in queries (`c++`,
  `a.b`), names starting with `-`, hidden and excluded folders filtered,
  files deleted since `updatedb` left out, and the coverage check. Note that
  `LOCATE_PATH` alone does not work when the system database is missing
  (plocate still opens the default first), hence `locate_db`.
  `tests/files.sh` now runs these checks with a real plocate when one is
  installed, and CI installs it.

## 0.6.0 (2026-11-09)

- **File search** (`--files`, *Find files* in NIRU Actions, or `/ name` in
  the unified view): the home folder without hidden folders, caches, the
  trash and build output (`.git`, `node_modules`, `target`, `__pycache__`,
  `.venv`, …), with recently used files (`recently-used.xbel`) first and
  listed when the field is empty. Multi-word, case- and diacritic-insensitive
  (`faktura aao` finds `faktura-åäö.pdf`); a word in the name ranks above one
  in a folder. Rows show the kind, the name and the folder (`~/Fakturor`).
  Enter opens with `xdg-open`, Ctrl+Enter opens the folder, Shift+Enter or
  Ctrl+C copies the path.
- Backends: `plocate` or mlocate when the database covers the roots, else
  `fd`/`fdfind`, else a built-in walker that lists the roots once per open
  (bounded to 250 000 entries and 8 s). Searches run in a worker, are
  cancelled by the next key and stop after 1.5 s; the footer names the
  backend and the time.
- New optional `[files]` section: `enabled`, `roots`, `exclude`, `backend`,
  `max_results`, `show_hidden`. Existing configurations need no change.
- `--list-files WORDS` prints what the search finds.
- New test `tests/files.sh` (every backend, recent files, Enter, Ctrl+Enter,
  Shift+Enter, the `/` prefix) in CI and the release workflow.
- install.sh installs this release by default.

## 0.5.1 (2026-11-08)

- **Capture view (`--clip`) for NIRUCLIP 0.4.0:** *Check camera*
  (`niruclip --check-camera`: privacy key/shutter, frozen picture, camera in
  use), *Camera preview* (a live window with the overlay shape), *Last
  recording → MP4/GIF* and *Share last recording* (MP4 through NIRU Share).
  A running recording with a camera problem shows a *Camera problem* row with
  NIRUCLIP's message. The status is read once per view instead of twice.
- NIRU Share names a pending video file a *recording* instead of an *image*.

## 0.5.0 (2026-11-08)

- **Keybinding cheat sheet** (`--keys`, NIRUWM's new `Super+/`). Rows come
  from `niructl keys --json` (NIRUWM 0.18.0): an English description for
  every action, your own `[[keys]] description`, and the keys other programs
  register in `~/.local/share/niru/keys.d`. Grouped with headings; search by
  words or by key (`super+t`, `ctrl alt space`); Enter runs the binding
  (`niructl keys run`) or a registered program's command; Ctrl+R shows what a
  pressed combination does or that it is free; clashes are marked *conflict*
  and the footer names the other program. An older niructl still gives the
  plain list.
- **Emoji and symbol picker** (`--emoji`, NIRUWM's new `Super+.`): Unicode
  16.0 emoji and 85 text symbols (©, ®, ™, arrows, °, ±, currency signs,
  typographic quotes) with English and Swedish CLDR names and keywords,
  compiled in (`data/emoji.tsv`, Unicode License v3). Color emoji are drawn
  from Noto Color Emoji's CBDT bitmaps (ttf-parser, png), shaped with the
  font's own ligatures, scaled once and cached; the font is memory-mapped and
  only opened when the first emoji row is drawn. Recents first; Tab and
  Shift+Tab cycle the skin tone (remembered). Enter pastes into the previous
  window and then restores the clipboard with every format it held;
  Shift+Enter only copies. `:name` in the unified view offers the best eight.
- **Colors view** (`--colors`, also *Colors* in NIRU Actions): the last ten
  colors from `~/.local/state/nirushot/colors.json` with swatches; Enter
  copies the hex. *Pick color* runs `nirushot pick` (NIRUSHOT 0.6.0).
- Characters the monospaced font lacks fall back to DejaVu Sans.
- New tests: `tests/pickers.sh` (emoji copy, tone, recents, Colors, cheat
  sheet Enter) in CI and the release workflow; first-paint covers the new
  views.
- install.sh installs this release by default.

## 0.4.0 (2026-11-07)

- Share view: one row per Discord webhook configured in NIRUSHARE
  (`nirushare discord list --json`, names only), *Share clipboard to Discord ·
  NAME*, or *Share image …* when the NIRUSHOT review opened the view.
- New preview view `share-discord:NAME`: it stages the content with
  `nirushare discord preview --json` and shows the target, content, size,
  number of messages and the start of the text. **Send** runs
  `nirushare discord confirm ID`, so exactly the previewed content is posted;
  **Cancel** returns to Share. Nothing is sent from the list itself.
- Needs NIRUSHARE 0.4.0 for the Discord rows; with an older NIRUSHARE they do
  not appear and everything else works as before.
- install.sh installs this release by default (it still named 0.2.45).

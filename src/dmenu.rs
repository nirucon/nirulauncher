//! `nirulauncher --dmenu`: a drop-in for `dmenu` and `rofi -dmenu` in
//! scripts.
//!
//! Lines are read from standard input (streamed: the window is up before the
//! input ends, and a huge list never holds back the first frame), filtered
//! with the launcher's matching (`rank::term_rank`, diacritics folded), and
//! the chosen line is printed on standard output. Escape exits with status 1,
//! like dmenu and rofi. The window is the launcher's: the same theme, font,
//! sizes and placement, and it closes when NIRULOCK locks the screen.
//!
//! Ranking: a better match comes first (exact, start, word, inside, then
//! letters in order); lines that match equally well keep their input order,
//! because the order of a script's list usually means something.

use crate::stdkeys::{self, KeyTable};
use crate::*;
use std::io::Write as _;
use std::os::fd::AsRawFd as _;

/// Bytes read from standard input before the first frame. Enough for any
/// ordinary menu (a few thousand short lines), so the window opens at its
/// final height; anything longer streams in after the first frame.
const FIRST_FRAME_READ: usize = 64 * 1024;
/// Bytes read per turn of the event loop, so keys are answered while a
/// long list is still arriving.
const READ_PER_TURN: usize = 1024 * 1024;
/// Above this many lines a search is split over the CPU cores.
const PARALLEL_LINES: usize = 16 * 1024;

pub(crate) const USAGE: &str = "\
Usage: nirulauncher --dmenu [OPTIONS] < LINES
       nirudmenu [OPTIONS] < LINES

Reads lines from standard input and prints the chosen one. Exit status 1
when cancelled (Escape). dmenu and rofi -dmenu options are accepted with one
or two dashes.

  -p, --prompt TEXT        prompt before the search field
  -l, --lines N            rows in the list (default: the launcher's max_rows)
  -i                       case-insensitive matching (the default)
      --case-sensitive     case-sensitive matching, no accent folding
      --multi, -multi-select
                           mark several lines (Ctrl+Space, Ctrl+Enter) and
                           print every marked line
      --password           hide the typed text and print it
      --index              print the 0-based index instead of the text
      --format FMT         rofi -format: s text, i index, d 1-based index,
                           q quoted text, f typed text, F quoted typed text
  -m, --mon, --monitor N|NAME
                           monitor by number (0 = primary) or RandR name;
                           negative or unset: the monitor with the pointer
  -b                       place the window at the bottom of the monitor
      --selected-row N     preselect line N (0-based)
      --select TEXT        preselect the first line equal to TEXT
      --filter TEXT        start with TEXT typed
      --mesg TEXT          a message in the footer
      --no-custom          only lines from the list can be chosen
      --auto-select        choose the only remaining line by itself
      --sep C              line separator (\\n by default, \\0 for NUL)
      --window-title TEXT  the window title (default NIRULANCHER)
  -v, --version            print the version

Ignored for compatibility: -f -fn -nb -nf -sb -sf -nhb -nhf -shb -shf -w
-theme -theme-str -font -matching -a -u -location -width -sync -markup-rows
-no-fixed-num-lines -normal-window -kb-*.";

/// Parsed command line.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Options {
    pub(crate) prompt: String,
    pub(crate) lines: Option<usize>,
    pub(crate) case_sensitive: bool,
    pub(crate) multi: bool,
    pub(crate) password: bool,
    pub(crate) format: String,
    pub(crate) monitor: Option<String>,
    pub(crate) bottom: bool,
    pub(crate) selected_row: Option<usize>,
    pub(crate) select: Option<String>,
    pub(crate) filter: String,
    pub(crate) message: Option<String>,
    pub(crate) no_custom: bool,
    pub(crate) auto_select: bool,
    pub(crate) separator: u8,
    pub(crate) title: String,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            prompt: String::new(),
            lines: None,
            case_sensitive: false,
            multi: false,
            password: false,
            format: "s".into(),
            monitor: None,
            bottom: false,
            selected_row: None,
            select: None,
            filter: String::new(),
            message: None,
            no_custom: false,
            auto_select: false,
            separator: b'\n',
            title: "NIRULANCHER".into(),
        }
    }
}

#[derive(Debug, PartialEq)]
pub(crate) enum Parsed {
    Run(Box<Options>),
    Version,
    Help,
}

/// Options of dmenu, rofi and their common patches that change only the
/// look or are not needed here; accepted and ignored.
const IGNORED_SWITCHES: &[&str] = &[
    "dmenu",
    "f",
    "fast",
    "sync",
    "markup-rows",
    "no-fixed-num-lines",
    "fixed-num-lines",
    "normal-window",
    "keep-right",
    "no-lazy-grab",
    "steal-focus",
    "show-icons",
    "no-show-icons",
    "c",
    "center",
    "no-config",
];
const IGNORED_VALUES: &[&str] = &[
    "fn",
    "font",
    "nb",
    "nf",
    "sb",
    "sf",
    "nhb",
    "nhf",
    "shb",
    "shf",
    "w",
    "theme",
    "theme-str",
    "matching",
    "a",
    "u",
    "location",
    "width",
    "ellipsize-mode",
    "display-columns",
    "display-column-separator",
    "async-pre-read",
    "dpi",
    "config",
    "x",
    "y",
    "eh",
    "bw",
];

fn separator(text: &str) -> std::result::Result<u8, String> {
    match text {
        "\\n" | "\n" => Ok(b'\n'),
        "\\0" | "\0" => Ok(0),
        "\\t" | "\t" => Ok(b'\t'),
        _ if text.len() == 1 => Ok(text.as_bytes()[0]),
        _ => Err(format!("--sep takes one character, not {text:?}")),
    }
}

/// Parse the options after `--dmenu` (or all of `nirudmenu`'s).
pub(crate) fn parse(args: &[String]) -> std::result::Result<Parsed, String> {
    let mut opts = Options::default();
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        // `--name=value` takes its value inline; `-name` never splits, as
        // rofi's `-theme-str` values contain `=`.
        let (name, mut inline) = if let Some(long) = arg.strip_prefix("--") {
            match long.split_once('=') {
                Some((name, value)) => (name, Some(value.to_string())),
                None => (long, None),
            }
        } else if let Some(short) = arg.strip_prefix('-').filter(|s| !s.is_empty()) {
            (short, None)
        } else {
            return Err(format!("unexpected argument {arg:?}"));
        };
        let mut value = |what: &str| -> std::result::Result<String, String> {
            if let Some(v) = inline.take() {
                return Ok(v);
            }
            i += 1;
            args.get(i)
                .cloned()
                .ok_or_else(|| format!("{arg} needs {what}"))
        };
        let number = |text: String| -> std::result::Result<usize, String> {
            text.trim()
                .parse::<usize>()
                .map_err(|_| format!("{arg} needs a number, not {text:?}"))
        };
        match name {
            "p" | "prompt" => opts.prompt = value("a prompt")?,
            "l" | "lines" => {
                let n = number(value("a number")?)?;
                // dmenu's `-l 0` is its one-line bar: the default list here.
                opts.lines = (n > 0).then_some(n);
            }
            "i" | "insensitive" | "case-insensitive" => opts.case_sensitive = false,
            "case-sensitive" | "s" => opts.case_sensitive = true,
            "multi" | "multi-select" => opts.multi = true,
            "password" => opts.password = true,
            "index" => opts.format = "i".into(),
            "format" => opts.format = value("a format")?,
            "m" | "mon" | "monitor" => opts.monitor = Some(value("a monitor")?),
            "b" | "bottom" => opts.bottom = true,
            "selected-row" | "preselect-row" => {
                opts.selected_row = Some(number(value("a row")?)?);
            }
            "select" | "preselect" => opts.select = Some(value("a line")?),
            "filter" | "query" => opts.filter = value("text")?,
            "mesg" | "message" => opts.message = Some(value("a message")?),
            "no-custom" | "only-match" => opts.no_custom = true,
            "auto-select" => opts.auto_select = true,
            "sep" | "separator" => opts.separator = separator(&value("a character")?)?,
            "window-title" | "title" => opts.title = value("a title")?,
            "v" | "version" => return Ok(Parsed::Version),
            "h" | "help" => return Ok(Parsed::Help),
            n if IGNORED_SWITCHES.contains(&n) => {}
            n if IGNORED_VALUES.contains(&n)
                || n.starts_with("kb-")
                || n.starts_with("me-")
                || n.starts_with("ml-") =>
            {
                value("a value")?;
            }
            _ => return Err(format!("unknown option {arg}")),
        }
        i += 1;
    }
    Ok(Parsed::Run(Box::new(opts)))
}

/// Quote for a POSIX shell, as rofi's `q` format does.
fn shell_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

/// One output line in rofi's `-format`: `index` is `None` for typed text.
pub(crate) fn format_output(fmt: &str, text: &str, index: Option<usize>, filter: &str) -> String {
    let mut out = String::new();
    for ch in fmt.chars() {
        match ch {
            's' => out.push_str(text),
            'i' => out.push_str(&index.map_or("-1".into(), |i| i.to_string())),
            'd' => out.push_str(&index.map_or("-1".into(), |i| (i + 1).to_string())),
            'q' => out.push_str(&shell_quote(text)),
            'f' => out.push_str(filter),
            'F' => out.push_str(&shell_quote(filter)),
            other => out.push(other),
        }
    }
    out
}

/// The match keys of one line: its lowercase text and that text with
/// diacritics folded, each `None` when it is the same as the one before.
pub(crate) struct Key {
    lower: Option<Box<str>>,
    folded: Option<Box<str>>,
}

impl Key {
    pub(crate) fn new(text: &str, case_sensitive: bool) -> Self {
        // Plain lowercase ASCII, the usual case, needs no copies.
        if case_sensitive || text.bytes().all(|b| b < 0x80 && !b.is_ascii_uppercase()) {
            return Self {
                lower: None,
                folded: None,
            };
        }
        let lower = text.to_lowercase();
        let folded = compose::fold(&lower);
        Self {
            folded: (folded != lower).then(|| folded.into_boxed_str()),
            lower: (lower != text).then(|| lower.into_boxed_str()),
        }
    }
}

/// The typed text split into terms, lowercased and folded once.
pub(crate) struct Terms {
    exact: Vec<String>,
    folded: Vec<String>,
}

impl Terms {
    pub(crate) fn new(query: &str, case_sensitive: bool) -> Self {
        let text = if case_sensitive {
            query.to_string()
        } else {
            query.to_lowercase()
        };
        let exact: Vec<String> = text.split_whitespace().map(str::to_string).collect();
        let folded = if case_sensitive {
            exact.clone()
        } else {
            exact.iter().map(|t| compose::fold(t)).collect()
        };
        Self { exact, folded }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.exact.is_empty()
    }

    /// The rank of a line, lower is better, or `None` when a term does not
    /// match. Each term ranks as in the launcher (`term_rank`), a match on
    /// the exact text ahead of the same match that needed folding.
    pub(crate) fn rank(&self, text: &str, key: &Key) -> Option<u16> {
        let lower = key.lower.as_deref().unwrap_or(text);
        let folded = key.folded.as_deref().unwrap_or(lower);
        let mut total = 0u16;
        for (term, term_folded) in self.exact.iter().zip(&self.folded) {
            let exact = term_rank(term, lower, "", "", "", "").map(|r| u16::from(r) * 2);
            // Folding changes nothing when neither side has an accent.
            let by_fold = if key.folded.is_none() && term == term_folded {
                None
            } else {
                term_rank(term_folded, folded, "", "", "", "").map(|r| u16::from(r) * 2 + 1)
            };
            total += match (exact, by_fold) {
                (Some(a), Some(b)) => a.min(b),
                (a, b) => a.or(b)?,
            };
        }
        Some(total)
    }
}

/// The input lines and their match keys.
#[derive(Default)]
pub(crate) struct Lines {
    pub(crate) text: Vec<String>,
    keys: Vec<Key>,
}

impl Lines {
    pub(crate) fn push(&mut self, text: String, case_sensitive: bool) {
        self.keys.push(Key::new(&text, case_sensitive));
        self.text.push(text);
    }

    pub(crate) fn len(&self) -> usize {
        self.text.len()
    }

    /// `(rank, index)` of the lines in `range` that match, best first and
    /// in input order within a rank.
    pub(crate) fn search(
        &self,
        terms: &Terms,
        range: std::ops::Range<usize>,
        threads: usize,
    ) -> Vec<(u16, u32)> {
        let scan = |range: std::ops::Range<usize>| -> Vec<(u16, u32)> {
            range
                .filter_map(|i| {
                    terms
                        .rank(&self.text[i], &self.keys[i])
                        .map(|rank| (rank, i as u32))
                })
                .collect()
        };
        let mut hits = if range.len() >= PARALLEL_LINES && threads > 1 {
            let chunk = range.len().div_ceil(threads);
            std::thread::scope(|scope| {
                let jobs: Vec<_> = (0..threads)
                    .map(|t| {
                        let start = range.start + t * chunk;
                        let end = (start + chunk).min(range.end);
                        scope.spawn(move || scan(start.min(end)..end))
                    })
                    .collect();
                jobs.into_iter()
                    .flat_map(|job| job.join().unwrap_or_default())
                    .collect::<Vec<_>>()
            })
        } else {
            scan(range)
        };
        hits.sort_unstable();
        hits
    }
}

/// Merge two sorted hit lists.
pub(crate) fn merge(a: Vec<(u16, u32)>, b: Vec<(u16, u32)>) -> Vec<(u16, u32)> {
    if a.is_empty() {
        return b;
    }
    if b.is_empty() {
        return a;
    }
    let mut out = Vec::with_capacity(a.len() + b.len());
    let (mut a, mut b) = (a.into_iter().peekable(), b.into_iter().peekable());
    loop {
        match (a.peek(), b.peek()) {
            (Some(x), Some(y)) => {
                if x <= y {
                    out.push(a.next().unwrap_or_default());
                } else {
                    out.push(b.next().unwrap_or_default());
                }
            }
            (Some(_), None) => out.extend(a.by_ref()),
            (None, Some(_)) => out.extend(b.by_ref()),
            (None, None) => break,
        }
    }
    out
}

/// Monitors from RandR, the primary first, with their output names.
fn monitors(c: &RustConnection, root: Window) -> Vec<(String, Rect)> {
    let Some(resources) = c
        .randr_get_screen_resources_current(root)
        .ok()
        .and_then(|r| r.reply().ok())
    else {
        return Vec::new();
    };
    let primary = c
        .randr_get_output_primary(root)
        .ok()
        .and_then(|r| r.reply().ok())
        .map(|r| r.output)
        .unwrap_or(0);
    let mut found = Vec::new();
    for output in resources.outputs {
        let Some(info) = c
            .randr_get_output_info(output, resources.config_timestamp)
            .ok()
            .and_then(|r| r.reply().ok())
        else {
            continue;
        };
        if info.connection != x11rb::protocol::randr::Connection::CONNECTED || info.crtc == 0 {
            continue;
        }
        let Some(crtc) = c
            .randr_get_crtc_info(info.crtc, resources.config_timestamp)
            .ok()
            .and_then(|r| r.reply().ok())
        else {
            continue;
        };
        if crtc.width == 0 || crtc.height == 0 {
            continue;
        }
        let rect = Rect {
            x: crtc.x,
            y: crtc.y,
            w: crtc.width,
            h: crtc.height,
        };
        found.push((
            output != primary,
            String::from_utf8_lossy(&info.name).into_owned(),
            rect,
        ));
    }
    // Primary first, the rest in RandR's order (a stable sort).
    found.sort_by_key(|(not_primary, _, _)| *not_primary);
    found
        .into_iter()
        .map(|(_, name, rect)| (name, rect))
        .collect()
}

/// The monitor `-m` names: a number counts from the primary (0), a name is
/// a RandR output; anything else, or nothing, is the pointer's monitor.
fn choose_monitor(c: &RustConnection, root: Window, spec: Option<&str>) -> Rect {
    let at_pointer = || {
        let (px, py) = point(c, root);
        monitor_at(c, root, px, py)
    };
    let Some(spec) = spec.map(str::trim) else {
        return at_pointer();
    };
    if spec.parse::<i64>().is_ok_and(|n| n < 0) {
        return at_pointer();
    }
    let list = monitors(c, root);
    let chosen = match spec.parse::<usize>() {
        Ok(n) => list.get(n).map(|(_, r)| *r),
        Err(_) => list
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(spec))
            .map(|(_, r)| *r),
    };
    chosen.unwrap_or_else(at_pointer)
}

/// What a key does in the menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Act {
    Help,
    Close,
    Quit,
    Find,
    Accept,
    Typed,
    PrintStay,
    Mark,
    MarkAll,
    Cancel,
    Down,
    Up,
    PageDown,
    PageUp,
    First,
    Last,
    Backspace,
    DeleteWord,
    Clear,
}

/// The menu's keys: the suite standard, then dmenu's and rofi's. The help
/// layer is drawn from this table.
fn key_table(opts: &Options) -> KeyTable<Act> {
    let enter = if opts.multi {
        "Print the marked lines, or the selected one"
    } else if opts.password {
        "Print the typed text"
    } else {
        "Print the selected line"
    };
    let typed = if opts.no_custom {
        ""
    } else {
        "Print the typed text"
    };
    let map = stdkeys::with_standard(KeyTable::new(), Act::Help, Act::Close, Act::Quit, Act::Find)
        .section("Choose")
        .bind("Enter, ~KP_Enter", Act::Accept, enter)
        .bind("Shift+Enter, ~Shift+KP_Enter", Act::Typed, typed);
    let map = if opts.multi {
        map.bind(
            "Ctrl+Space, Ctrl+Enter, ~Ctrl+KP_Enter",
            Act::Mark,
            "Mark or unmark the line",
        )
        .bind(
            "Ctrl+A",
            Act::MarkAll,
            "Mark every shown line, or unmark them",
        )
    } else {
        map.bind(
            "Ctrl+Enter, ~Ctrl+KP_Enter",
            Act::PrintStay,
            "Print the line and stay open",
        )
    };
    map.bind("Ctrl+C, ~Ctrl+[", Act::Cancel, "Cancel")
        .section("Move")
        .bind("Down, Tab, Ctrl+N", Act::Down, "Next line")
        .bind("Up, Shift+Tab, Ctrl+P", Act::Up, "Previous line")
        .bind("PgDn", Act::PageDown, "Next page")
        .bind("PgUp", Act::PageUp, "Previous page")
        .bind("Home", Act::First, "First line")
        .bind("End", Act::Last, "Last line")
        .section("Edit")
        .bind("Backspace, ~Ctrl+H", Act::Backspace, "Delete a character")
        .bind("Ctrl+Backspace", Act::DeleteWord, "Delete a word")
        .bind("Ctrl+U", Act::Clear, "Delete all the text")
}

/// How a run ends.
#[derive(Debug, PartialEq)]
enum Exit {
    Cancel,
    Print(Vec<String>),
}

/// What Enter chooses.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Accept {
    /// The selected line, or the marked ones.
    Selection,
    /// The typed text (Shift+Enter).
    Typed,
}

struct Dmenu {
    opts: Options,
    c: RustConnection,
    root: Window,
    win: Window,
    gc: Gcontext,
    palette: crate::config::Palette,
    renderer: Renderer,
    keymap: Keymap,
    compose: compose::BuiltinCompose,
    handoff: crate::handoff::Handoff,
    owns_handoff: bool,
    wm_delete: Atom,
    lines: Lines,
    /// Matching lines, `(rank, index)`, best first.
    hits: Vec<(u16, u32)>,
    marked: Vec<bool>,
    marked_count: usize,
    terms: Terms,
    query: String,
    selected: usize,
    offset: usize,
    rows: usize,
    /// Rows of the list, and of the help layer (the window grows to it).
    list_rows: usize,
    help_rows: usize,
    monitor: Rect,
    width: u16,
    height: u16,
    row_height: i16,
    padding: i16,
    /// Standard input has ended (or is a terminal).
    eof: bool,
    /// The start of a line whose separator has not arrived yet.
    partial: Vec<u8>,
    buffer: Vec<u8>,
    /// The user moved the selection, so arriving lines keep it.
    moved: bool,
    /// `--select`/`--selected-row` still waits for its line.
    preselect: bool,
    /// Enter pressed before any line matched while input was arriving.
    enter_after_load: Option<Accept>,
    keys: KeyTable<Act>,
    help: bool,
    help_offset: usize,
    threads: usize,
    dirty: bool,
    mark_glyph: char,
    bullet: char,
}

/// `nirulauncher --dmenu ARGS`: run, print, and return the exit status.
pub(crate) fn main(args: &[String]) -> i32 {
    let opts = match parse(args) {
        Ok(Parsed::Run(opts)) => *opts,
        Ok(Parsed::Version) => {
            println!("NIRULAUNCHER {} (dmenu mode)", env!("CARGO_PKG_VERSION"));
            return 0;
        }
        Ok(Parsed::Help) => {
            println!("{USAGE}");
            return 0;
        }
        Err(e) => {
            eprintln!("nirulauncher --dmenu: {e}");
            eprintln!("{USAGE}");
            return 2;
        }
    };
    match Dmenu::open(opts).and_then(|mut menu| menu.run()) {
        Ok(Exit::Print(lines)) => {
            let mut out = std::io::stdout().lock();
            for line in lines {
                if writeln!(out, "{line}").is_err() {
                    return 1;
                }
            }
            if out.flush().is_err() {
                return 1;
            }
            0
        }
        Ok(Exit::Cancel) => 1,
        Err(e) => {
            eprintln!("nirulauncher --dmenu: {e}");
            2
        }
    }
}

impl Dmenu {
    fn open(opts: Options) -> Result<Self> {
        let cfg = Config::load()?;
        let (c, screen) = x11rb::connect(None)?;
        let root = c.setup().roots[screen].root;
        let stdin_tty = unsafe { libc::isatty(0) } == 1;
        let (_, line_height) = Renderer::measure(cfg.font_path.as_deref(), cfg.font_size)?;
        let row_height = cfg.row_height.max(line_height + 8);
        let padding = cfg.padding.max((line_height / 2).max(8));
        let threads = std::thread::available_parallelism()
            .map(|n| n.get().min(8))
            .unwrap_or(1);
        let terms = Terms::new(&opts.filter, opts.case_sensitive);
        let mut menu_lines = Lines::default();
        let mut partial = Vec::new();
        let mut buffer = vec![0u8; 256 * 1024];
        // What is already in the pipe decides the height: a short menu
        // opens as tall as its lines, a long or slow one at full height.
        let mut eof = stdin_tty;
        if !eof {
            eof = read_input(
                &mut buffer,
                &mut partial,
                &mut menu_lines,
                &opts,
                FIRST_FRAME_READ,
            );
        }
        let limit = opts.lines.unwrap_or(cfg.max_rows).max(1);
        let rows = if eof {
            menu_lines.len().clamp(1, limit)
        } else {
            limit
        };
        let monitor = choose_monitor(&c, root, opts.monitor.as_deref());
        let width = cfg.width.min((monitor.w as i16).max(200) as u16);
        let keys = key_table(&opts);
        // The help layer may need more rows than a short menu has: the
        // window grows while it is open, so the frame is drawn that tall.
        let help_rows = stdkeys::help_rows(&keys.help())
            .len()
            .min(cfg.max_rows.max(rows))
            .max(rows);
        let place = |rows: usize| -> (i16, i16) {
            let height = (row_height + padding * 2 + row_height + rows as i16 * row_height)
                .min(monitor.h as i16)
                .max(row_height * 3 + padding * 2);
            let y = if opts.bottom {
                (monitor.y + monitor.h as i16 - height).max(monitor.y)
            } else {
                (monitor.y + (monitor.h as i16 - height) / 2).max(monitor.y)
            };
            (y, height)
        };
        let (y, height) = place(rows);
        let (_, tallest) = place(help_rows);
        let x = (monitor.x + (monitor.w as i16 - width as i16) / 2).max(monitor.x);
        let win = c.generate_id()?;
        let gc = c.generate_id()?;
        let renderer = Renderer::new(
            &c,
            root,
            cfg.font_path.as_deref(),
            cfg.font_size,
            width,
            tallest as u16,
        )?;
        c.create_window(
            0,
            win,
            root,
            x,
            y,
            width,
            height as u16,
            0,
            WindowClass::INPUT_OUTPUT,
            0,
            &CreateWindowAux::new()
                .background_pixel(cfg.palette.background)
                .event_mask(EventMask::EXPOSURE | EventMask::KEY_PRESS | EventMask::BUTTON_PRESS),
        )?;
        c.create_gc(gc, win, &CreateGCAux::new())?;
        // The launcher's class, so window manager rules treat both alike.
        set_utf8(&c, win, intern(&c, "_NET_WM_NAME")?, &opts.title)?;
        c.change_property8(
            PropMode::REPLACE,
            win,
            AtomEnum::WM_NAME,
            intern(&c, "UTF8_STRING")?,
            opts.title.as_bytes(),
        )?;
        c.change_property8(
            PropMode::REPLACE,
            win,
            AtomEnum::WM_CLASS,
            AtomEnum::STRING,
            b"nirulauncher\0NIRULANCHER\0",
        )?;
        c.change_property32(
            PropMode::REPLACE,
            win,
            intern(&c, "_NET_WM_WINDOW_TYPE")?,
            AtomEnum::ATOM,
            &[intern(&c, "_NET_WM_WINDOW_TYPE_DIALOG")?],
        )?;
        c.change_property32(
            PropMode::REPLACE,
            win,
            intern(&c, "_NET_WM_PID")?,
            AtomEnum::CARDINAL,
            &[std::process::id()],
        )?;
        let wm_delete = intern(&c, "WM_DELETE_WINDOW")?;
        c.change_property32(
            PropMode::REPLACE,
            win,
            intern(&c, "WM_PROTOCOLS")?,
            AtomEnum::ATOM,
            &[wm_delete],
        )?;
        // Own the launcher's name while open, so NIRULOCK can ask this
        // window to close before it locks, unless a launcher is open; the
        // menu then still works, it only cannot be asked.
        let handoff = crate::handoff::Handoff::new(&c)?;
        let owns_handoff = !handoff.is_running(&c)?;
        if owns_handoff {
            handoff.claim(&c, win)?;
        }
        c.map_window(win)?;
        wait_until_viewable(&c, win)?;
        let keymap = Keymap::load(&c);
        let mark_glyph = if renderer.covers('✓') { '✓' } else { '*' };
        let bullet = if renderer.covers('•') { '•' } else { '*' };
        let mut menu = Self {
            query: opts.filter.clone(),
            preselect: opts.select.is_some() || opts.selected_row.is_some(),
            opts,
            c,
            root,
            win,
            gc,
            palette: cfg.palette,
            renderer,
            keymap,
            compose: compose::BuiltinCompose::default(),
            handoff,
            owns_handoff,
            wm_delete,
            lines: Lines::default(),
            hits: Vec::new(),
            marked: Vec::new(),
            marked_count: 0,
            terms,
            selected: 0,
            offset: 0,
            rows,
            list_rows: rows,
            help_rows,
            monitor,
            width,
            height: height as u16,
            row_height,
            padding,
            eof,
            partial,
            buffer,
            moved: false,
            enter_after_load: None,
            help: false,
            help_offset: 0,
            keys,
            threads,
            dirty: true,
            mark_glyph,
            bullet,
        };
        let early = std::mem::take(&mut menu_lines);
        menu.lines = early;
        menu.lines_added(0);
        menu.draw()?;
        menu.grab();
        Ok(menu)
    }

    /// Take the keyboard like dmenu: a key binding that started the script
    /// may still hold it for a moment, so try for up to 100 ms. The pointer
    /// is taken as in the launcher, so a click outside cancels.
    fn grab(&mut self) {
        for _ in 0..100 {
            let ok = self
                .c
                .grab_keyboard(
                    false,
                    self.win,
                    x11rb::CURRENT_TIME,
                    GrabMode::ASYNC,
                    GrabMode::ASYNC,
                )
                .ok()
                .and_then(|r| r.reply().ok())
                .is_some_and(|r| r.status == GrabStatus::SUCCESS);
            if ok {
                break;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        let _ = self.c.grab_pointer(
            true,
            self.root,
            EventMask::BUTTON_PRESS,
            GrabMode::ASYNC,
            GrabMode::ASYNC,
            x11rb::NONE,
            x11rb::NONE,
            x11rb::CURRENT_TIME,
        );
        let _ = self
            .c
            .set_input_focus(InputFocus::POINTER_ROOT, self.win, x11rb::CURRENT_TIME);
        let _ = self.c.flush();
    }

    fn close(&mut self) {
        let _ = self.c.ungrab_keyboard(x11rb::CURRENT_TIME);
        let _ = self.c.ungrab_pointer(x11rb::CURRENT_TIME);
        if self.owns_handoff {
            self.handoff.release(&self.c);
        }
        let _ = self.c.destroy_window(self.win);
        let _ = self.c.flush();
    }

    fn run(&mut self) -> Result<Exit> {
        let exit = self.event_loop();
        self.close();
        exit
    }

    fn event_loop(&mut self) -> Result<Exit> {
        let xfd = self.c.stream().as_raw_fd();
        loop {
            while let Some(event) = self.c.poll_for_event()? {
                if let Some(exit) = self.event(event)? {
                    return Ok(exit);
                }
            }
            if let Some(exit) = self.after_input() {
                return Ok(exit);
            }
            if self.dirty {
                self.draw()?;
            }
            self.c.flush()?;
            let mut fds = [
                libc::pollfd {
                    fd: xfd,
                    events: libc::POLLIN,
                    revents: 0,
                },
                libc::pollfd {
                    fd: 0,
                    events: libc::POLLIN,
                    revents: 0,
                },
            ];
            let count = if self.eof { 1 } else { 2 };
            let ready = unsafe { libc::poll(fds.as_mut_ptr(), count, -1) };
            if ready < 0 {
                let err = std::io::Error::last_os_error();
                if err.kind() == std::io::ErrorKind::Interrupted {
                    continue;
                }
                return Err(err.into());
            }
            if !self.eof && fds[1].revents != 0 {
                let from = self.lines.len();
                self.eof = read_input(
                    &mut self.buffer,
                    &mut self.partial,
                    &mut self.lines,
                    &self.opts,
                    READ_PER_TURN,
                );
                self.lines_added(from);
            }
        }
    }

    /// Enter waiting for input, and `--auto-select`, once input has ended.
    fn after_input(&mut self) -> Option<Exit> {
        if !self.eof {
            return None;
        }
        if let Some(accept) = self.enter_after_load.take() {
            if let Some(exit) = self.accept(accept) {
                return Some(exit);
            }
        }
        if self.opts.auto_select && self.hits.len() == 1 && !self.lines.text.is_empty() {
            return self.accept(Accept::Selection);
        }
        None
    }

    /// New lines from `from` on: match them and keep the selection.
    fn lines_added(&mut self, from: usize) {
        let to = self.lines.len();
        if to > from || self.eof {
            self.dirty = true;
        }
        if to == from {
            self.apply_preselect(from);
            return;
        }
        self.marked.resize(to, false);
        let keep = self.kept_line();
        if self.terms.is_empty() || self.opts.password {
            self.hits.extend((from..to).map(|i| (0, i as u32)));
        } else {
            let new = self.lines.search(&self.terms, from..to, self.threads);
            let old = std::mem::take(&mut self.hits);
            self.hits = merge(old, new);
        }
        self.restore_line(keep);
        self.apply_preselect(from);
    }

    fn kept_line(&self) -> Option<u32> {
        if self.moved {
            self.hits.get(self.selected).map(|hit| hit.1)
        } else {
            None
        }
    }

    fn restore_line(&mut self, keep: Option<u32>) {
        if let Some(line) = keep {
            if let Some(at) = self.hits.iter().position(|hit| hit.1 == line) {
                self.selected = at;
            }
        }
        self.reveal();
    }

    /// `--selected-row` and `--select`, once their line has arrived.
    fn apply_preselect(&mut self, from: usize) {
        if !self.preselect || self.moved {
            return;
        }
        let target = if let Some(row) = self.opts.selected_row {
            (row < self.lines.len()).then_some(row)
        } else if let Some(wanted) = &self.opts.select {
            let exact = (from..self.lines.len()).find(|&i| self.lines.text[i] == *wanted);
            exact.or_else(|| {
                // At the end, the first line that contains it.
                let wanted = wanted.to_lowercase();
                self.eof
                    .then(|| {
                        (0..self.lines.len())
                            .find(|&i| self.lines.text[i].to_lowercase().contains(&wanted))
                    })
                    .flatten()
            })
        } else {
            None
        };
        if let Some(line) = target {
            if let Some(at) = self.hits.iter().position(|hit| hit.1 as usize == line) {
                self.selected = at;
                self.reveal();
            }
            self.preselect = false;
        } else if self.eof {
            self.preselect = false;
        }
    }

    fn refilter(&mut self) {
        self.terms = Terms::new(&self.query, self.opts.case_sensitive);
        self.hits = if self.terms.is_empty() || self.opts.password {
            (0..self.lines.len() as u32).map(|i| (0, i)).collect()
        } else {
            self.lines
                .search(&self.terms, 0..self.lines.len(), self.threads)
        };
        self.selected = 0;
        self.offset = 0;
        self.moved = false;
        self.dirty = true;
    }

    fn reveal(&mut self) {
        let rows = self.rows.max(1);
        if self.selected >= self.hits.len() {
            self.selected = self.hits.len().saturating_sub(1);
        }
        if self.selected < self.offset {
            self.offset = self.selected;
        } else if self.selected >= self.offset + rows {
            self.offset = self.selected + 1 - rows;
        }
    }

    /// Open or close the help layer; a short menu grows while it is open.
    fn set_help(&mut self, on: bool) {
        if self.help == on {
            return;
        }
        self.help = on;
        self.help_offset = 0;
        self.dirty = true;
        self.rows = if on { self.help_rows } else { self.list_rows };
        let height = (self.row_height * 2 + self.padding * 2 + self.rows as i16 * self.row_height)
            .min(self.monitor.h as i16)
            .max(self.row_height * 3 + self.padding * 2);
        if height as u16 != self.height {
            let y = if self.opts.bottom {
                (self.monitor.y + self.monitor.h as i16 - height).max(self.monitor.y)
            } else {
                (self.monitor.y + (self.monitor.h as i16 - height) / 2).max(self.monitor.y)
            };
            self.height = height as u16;
            let _ = self.c.configure_window(
                self.win,
                &ConfigureWindowAux::new()
                    .y(i32::from(y))
                    .height(u32::from(self.height)),
            );
        }
        self.reveal();
    }

    fn move_selection(&mut self, delta: i64) {
        if self.help {
            let max = self.help_rows().len().saturating_sub(self.rows);
            self.help_offset = (self.help_offset as i64 + delta).clamp(0, max as i64) as usize;
            self.dirty = true;
            return;
        }
        if self.hits.is_empty() {
            return;
        }
        let last = self.hits.len() as i64 - 1;
        self.selected = (self.selected as i64 + delta).clamp(0, last) as usize;
        self.moved = true;
        self.reveal();
        self.dirty = true;
    }

    fn toggle_mark(&mut self) {
        let Some(&(_, line)) = self.hits.get(self.selected) else {
            return;
        };
        let mark = &mut self.marked[line as usize];
        *mark = !*mark;
        if *mark {
            self.marked_count += 1;
        } else {
            self.marked_count -= 1;
        }
        self.move_selection(1);
        self.dirty = true;
    }

    /// Ctrl+A: mark every shown line, or unmark them when all are marked.
    fn mark_all(&mut self) {
        let all = self.hits.iter().all(|&(_, i)| self.marked[i as usize]);
        for &(_, i) in &self.hits {
            let mark = &mut self.marked[i as usize];
            if *mark == all {
                *mark = !all;
                if all {
                    self.marked_count -= 1;
                } else {
                    self.marked_count += 1;
                }
            }
        }
        self.dirty = true;
    }

    fn output(&self, text: &str, index: Option<usize>) -> String {
        format_output(&self.opts.format, text, index, &self.query)
    }

    /// The result of Enter, or `None` when it has nothing to choose yet.
    fn accept(&self, accept: Accept) -> Option<Exit> {
        let typed = || -> Option<Exit> {
            if self.opts.no_custom {
                return None;
            }
            Some(Exit::Print(vec![self.output(&self.query, None)]))
        };
        if self.opts.password
            && (!self.query.is_empty() || self.hits.is_empty() || accept == Accept::Typed)
        {
            return Some(Exit::Print(vec![self.output(&self.query, None)]));
        }
        if accept == Accept::Typed {
            return typed();
        }
        if self.opts.multi && self.marked_count > 0 {
            let lines = self
                .marked
                .iter()
                .enumerate()
                .filter(|(_, &marked)| marked)
                .map(|(i, _)| self.output(&self.lines.text[i], Some(i)))
                .collect();
            return Some(Exit::Print(lines));
        }
        match self.hits.get(self.selected) {
            Some(&(_, line)) => {
                let line = line as usize;
                Some(Exit::Print(vec![
                    self.output(&self.lines.text[line], Some(line))
                ]))
            }
            None => typed(),
        }
    }

    /// Ctrl+Enter without `--multi`: print the line now and stay open, as
    /// dmenu does.
    fn print_and_stay(&mut self) {
        if let Some(&(_, line)) = self.hits.get(self.selected) {
            let line = line as usize;
            let text = self.output(&self.lines.text[line], Some(line));
            let mut out = std::io::stdout().lock();
            let _ = writeln!(out, "{text}");
            let _ = out.flush();
        }
    }

    fn event(&mut self, event: Event) -> Result<Option<Exit>> {
        match event {
            Event::KeyPress(e) => return Ok(self.key(e.detail, e.state)),
            Event::ButtonPress(e) => {
                if e.event != self.win {
                    return Ok(Some(Exit::Cancel));
                }
                match e.detail {
                    4 | 6 => self.move_selection(-1),
                    5 | 7 => self.move_selection(1),
                    // A click closes the help layer, never acts under it.
                    _ if self.help => self.set_help(false),
                    _ => {
                        if let Some(at) = self.row_at(e.event_y) {
                            self.selected = at;
                            return Ok(self.accept(Accept::Selection));
                        }
                    }
                }
            }
            Event::Expose(e) if e.count == 0 => self.dirty = true,
            Event::MappingNotify(e) if e.request != Mapping::POINTER => {
                self.keymap = Keymap::load(&self.c);
                self.compose.reset();
            }
            Event::ClientMessage(e) if self.handoff.is_lock(e.type_) => {
                // NIRULOCK cannot take a grab this client holds: go.
                return Ok(Some(Exit::Cancel));
            }
            Event::ClientMessage(e) if self.handoff.is_activate(e.type_) => {
                let _ = self.c.configure_window(
                    self.win,
                    &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE),
                );
                let _ =
                    self.c
                        .set_input_focus(InputFocus::POINTER_ROOT, self.win, x11rb::CURRENT_TIME);
            }
            Event::ClientMessage(e)
                if e.format == 32 && e.data.as_data32()[0] == self.wm_delete =>
            {
                return Ok(Some(Exit::Cancel));
            }
            Event::Error(e) => eprintln!("nirulauncher --dmenu: X11 error: {e:?}"),
            _ => {}
        }
        Ok(None)
    }

    fn key(&mut self, keycode: u8, state: KeyButMask) -> Option<Exit> {
        let sym = self.keymap.symbol(keycode, state);
        let key = if compose::is_function(sym) {
            self.compose.reset();
            sym
        } else {
            match self.compose.feed(sym) {
                compose::Compose::Pass => sym,
                compose::Compose::Composed(ch) => compose::char_keysym(ch),
                compose::Compose::Composing | compose::Compose::Cancelled => return None,
            }
        };
        let ev = stdkeys::key_ev(self.keymap.keysyms(keycode), key, state);
        let field_empty = self.query.is_empty() && !self.opts.password;
        let act = if stdkeys::typed_in_field(&ev, field_empty) {
            None
        } else {
            self.keys.lookup(&ev)
        };
        if self.help {
            // The help layer: keys that close it, scroll it or quit; text
            // closes it and is typed.
            match act {
                Some(Act::Help | Act::Close | Act::Find | Act::Accept) => {
                    self.set_help(false);
                    return None;
                }
                Some(Act::Quit | Act::Cancel) => return Some(Exit::Cancel),
                Some(Act::Down) => self.move_selection(1),
                Some(Act::Up) => self.move_selection(-1),
                Some(Act::PageDown) => self.move_selection(self.rows.max(1) as i64),
                Some(Act::PageUp) => self.move_selection(-(self.rows.max(1) as i64)),
                _ => {}
            }
            if act.is_some() {
                return None;
            }
        }
        match act {
            Some(Act::Help) => self.set_help(true),
            Some(Act::Close | Act::Quit | Act::Cancel) => return Some(Exit::Cancel),
            // The search field is always active.
            Some(Act::Find) => {}
            Some(Act::Accept) => {
                // Enter before any line matched, while lines still arrive,
                // waits for them (Shift+Enter never needs to).
                if !self.eof && self.hits.is_empty() && !self.opts.password {
                    self.enter_after_load = Some(Accept::Selection);
                    self.dirty = true;
                    return None;
                }
                return self.accept(Accept::Selection);
            }
            Some(Act::Typed) => return self.accept(Accept::Typed),
            Some(Act::PrintStay) => self.print_and_stay(),
            Some(Act::Mark) => self.toggle_mark(),
            Some(Act::MarkAll) => self.mark_all(),
            Some(Act::Down) => self.move_selection(1),
            Some(Act::Up) => self.move_selection(-1),
            Some(Act::PageDown) => self.move_selection(self.rows.max(1) as i64),
            Some(Act::PageUp) => self.move_selection(-(self.rows.max(1) as i64)),
            Some(Act::First) => self.move_selection(-(self.hits.len() as i64)),
            Some(Act::Last) => self.move_selection(self.hits.len() as i64),
            Some(Act::Backspace) => {
                self.query.pop();
                self.refilter();
            }
            Some(Act::DeleteWord) => {
                delete_word(&mut self.query);
                self.refilter();
            }
            Some(Act::Clear) => {
                self.query.clear();
                self.refilter();
            }
            None if !ev.ctrl && !ev.alt && is_text_key(key) => {
                if let Some(ch) = key_char(key) {
                    self.set_help(false);
                    self.query.push(ch);
                    self.refilter();
                }
            }
            None => {}
        }
        if self.opts.auto_select && self.eof && self.hits.len() == 1 && !self.query.is_empty() {
            return self.accept(Accept::Selection);
        }
        None
    }

    fn row_at(&self, y: i16) -> Option<usize> {
        let header = self.row_height + self.padding * 2;
        if y < header {
            return None;
        }
        let line = ((y - header) / self.row_height) as usize;
        let index = self.offset + line;
        (line < self.rows && index < self.hits.len()).then_some(index)
    }

    /// The rows of the help layer, from the key table.
    fn help_rows(&self) -> Vec<(String, &'static str)> {
        stdkeys::help_rows(&self.keys.help())
    }

    fn draw(&mut self) -> Result<()> {
        self.dirty = false;
        let pal = self.palette;
        let pad = self.padding;
        let row = self.row_height;
        let header_h = row + pad * 2;
        let advance = self.renderer.advance.max(1);
        let columns = ((self.width as i16 - pad * 2) / advance).max(1);
        self.renderer.clear(&self.c, self.gc, pal.background)?;
        self.renderer.fill(
            &self.c,
            self.gc,
            Rectangle {
                x: 0,
                y: 0,
                width: self.width,
                height: header_h as u16,
            },
            pal.surface,
        )?;
        // The prompt, then the typed text (dots for a password).
        let baseline = pad + self.renderer.line_height + 2;
        let mut x = pad;
        if !self.opts.prompt.is_empty() {
            let prompt = truncate(&self.opts.prompt, (columns / 2).max(1));
            self.renderer.line(
                &self.c,
                self.gc,
                x,
                baseline,
                &prompt,
                pal.accent,
                pal.surface,
            )?;
            x += (prompt.chars().count() as i16 + 1) * advance;
        }
        let room = (columns - (x - pad) / advance).max(1);
        if self.query.is_empty() {
            let hint = if self.opts.password {
                "Type the text"
            } else if self.help {
                "Keys"
            } else {
                "Type to filter"
            };
            self.renderer.line(
                &self.c,
                self.gc,
                x,
                baseline,
                &truncate(hint, room),
                pal.muted,
                pal.surface,
            )?;
        } else {
            let shown: String = if self.opts.password {
                std::iter::repeat_n(self.bullet, self.query.chars().count()).collect()
            } else {
                self.query.clone()
            };
            // Keep the end of a long text in view, where typing happens.
            let count = shown.chars().count();
            let tail: String = shown
                .chars()
                .skip(count.saturating_sub(room as usize))
                .collect();
            self.renderer.line(
                &self.c,
                self.gc,
                x,
                baseline,
                &tail,
                pal.foreground,
                pal.surface,
            )?;
        }
        if self.help {
            self.draw_help(header_h, columns)?;
        } else {
            self.draw_rows(header_h, columns)?;
        }
        // Footer: the message or the hints, and the count on the right.
        let count = if self.eof {
            format!("{}/{}", self.hits.len(), self.lines.len())
        } else {
            format!("{}/{}…", self.hits.len(), self.lines.len())
        };
        let left = if self.enter_after_load.is_some() {
            "Waiting for input · Shift+Enter prints the typed text".to_string()
        } else if let Some(message) = &self.opts.message {
            message.clone()
        } else if self.help {
            "Esc, F1 or ? closes the keys · ↑↓ scroll".to_string()
        } else if self.opts.multi {
            format!(
                "{} marked · Ctrl+Space marks · Enter prints · F1 keys · Esc cancels",
                self.marked_count
            )
        } else if self.opts.password {
            "Enter prints the text · Esc cancels".to_string()
        } else {
            "Enter selects · Shift+Enter typed text · F1 keys · Esc cancels".to_string()
        };
        let count_cols = count.chars().count() as i16;
        let left_room = (columns - count_cols - 2).max(1);
        let fy = self.height as i16 - pad / 2 - 2;
        let colour = if self.enter_after_load.is_some() {
            pal.warning
        } else {
            pal.muted
        };
        self.renderer.line(
            &self.c,
            self.gc,
            pad,
            fy,
            &truncate(&left, left_room),
            colour,
            pal.background,
        )?;
        if !self.opts.password {
            let cx = self.width as i16 - pad - count_cols * advance;
            self.renderer.line(
                &self.c,
                self.gc,
                cx,
                fy,
                &count,
                pal.disabled,
                pal.background,
            )?;
        }
        self.renderer
            .present(&self.c, self.gc, self.win, self.width)?;
        Ok(())
    }

    fn draw_rows(&mut self, header_h: i16, columns: i16) -> Result<()> {
        let pal = self.palette;
        let pad = self.padding;
        let row = self.row_height;
        let advance = self.renderer.advance.max(1);
        let visible = self.rows.min(self.hits.len().saturating_sub(self.offset));
        let typed = if self.opts.password {
            String::new()
        } else {
            self.query.trim().to_string()
        };
        for line in 0..visible {
            let position = self.offset + line;
            let index = self.hits[position].1 as usize;
            let y = header_h + line as i16 * row;
            let selected = position == self.selected;
            let bg = if selected {
                pal.selected
            } else {
                pal.background
            };
            if selected {
                self.renderer.fill(
                    &self.c,
                    self.gc,
                    Rectangle {
                        x: pad / 2,
                        y,
                        width: self.width.saturating_sub(pad as u16),
                        height: row as u16,
                    },
                    bg,
                )?;
                self.renderer.fill(
                    &self.c,
                    self.gc,
                    Rectangle {
                        x: pad / 2,
                        y,
                        width: 3,
                        height: row as u16,
                    },
                    pal.accent,
                )?;
            }
            let baseline = y + row / 2 + self.renderer.line_height / 2 - 2;
            let text = self.lines.text[index].replace('\t', " ");
            let prefix = if self.opts.multi {
                if self.marked[index] {
                    format!("{} ", self.mark_glyph)
                } else {
                    "  ".to_string()
                }
            } else {
                String::new()
            };
            let shift = prefix.chars().count();
            let label = format!("{prefix}{text}");
            let shown = truncate(&label, columns);
            self.renderer
                .line(&self.c, self.gc, pad, baseline, &shown, pal.foreground, bg)?;
            if self.opts.multi && self.marked[index] {
                self.renderer.line(
                    &self.c,
                    self.gc,
                    pad,
                    baseline,
                    &self.mark_glyph.to_string(),
                    pal.success,
                    bg,
                )?;
            }
            if typed.is_empty() {
                continue;
            }
            // The matched letters are underlined, as in the launcher.
            let item = Item {
                key: String::new(),
                group: String::new(),
                name: text,
                detail: String::new(),
                keywords: String::new(),
                favorite: false,
                target: Target::Info,
            };
            let found = highlight(&item, &typed);
            let shown_count = shown.chars().count();
            let full = label.chars().count();
            let thickness = (self.renderer.line_height / 14).max(1);
            for position in found.positions {
                let column = position + shift;
                if column >= shown_count || (column + 1 >= shown_count && shown_count < full) {
                    continue;
                }
                self.renderer.fill(
                    &self.c,
                    self.gc,
                    Rectangle {
                        x: pad + column as i16 * advance,
                        y: baseline + 2,
                        width: advance as u16,
                        height: thickness as u16,
                    },
                    pal.foreground,
                )?;
            }
        }
        if self.hits.is_empty() {
            let text = if !self.eof && self.lines.len() == 0 {
                "Reading input…"
            } else if !self.eof {
                "No match yet; more input is arriving…"
            } else if self.opts.password {
                ""
            } else if self.opts.no_custom {
                "No match"
            } else if self.lines.len() == 0 {
                "No input lines: Enter prints the typed text"
            } else {
                "No match: Enter prints the typed text"
            };
            let baseline = header_h + row / 2 + self.renderer.line_height / 2 - 2;
            self.renderer.line(
                &self.c,
                self.gc,
                pad,
                baseline,
                &truncate(text, columns),
                pal.muted,
                pal.background,
            )?;
        }
        Ok(())
    }

    fn draw_help(&mut self, header_h: i16, columns: i16) -> Result<()> {
        let rows = self.help_rows();
        let layout = stdkeys::HelpLayout {
            top: header_h,
            row_height: self.row_height,
            padding: self.padding,
            columns,
            rows: self.rows,
            offset: self.help_offset,
        };
        stdkeys::draw_help(
            &mut self.renderer,
            &self.c,
            self.gc,
            &self.palette,
            &rows,
            &layout,
        )
    }
}

/// Read what standard input has, up to `budget` bytes, without blocking.
/// Returns `true` at the end of input.
fn read_input(
    buffer: &mut [u8],
    partial: &mut Vec<u8>,
    lines: &mut Lines,
    opts: &Options,
    budget: usize,
) -> bool {
    let mut taken = 0;
    while taken < budget {
        let mut fd = libc::pollfd {
            fd: 0,
            events: libc::POLLIN,
            revents: 0,
        };
        if unsafe { libc::poll(&mut fd, 1, 0) } <= 0 {
            return false;
        }
        let want = buffer.len().min(budget - taken).max(1);
        let n = unsafe { libc::read(0, buffer.as_mut_ptr().cast(), want) };
        if n < 0 {
            let err = std::io::Error::last_os_error();
            match err.kind() {
                std::io::ErrorKind::Interrupted => continue,
                std::io::ErrorKind::WouldBlock => return false,
                _ => break,
            }
        }
        if n == 0 {
            break;
        }
        taken += n as usize;
        split_lines(&buffer[..n as usize], partial, lines, opts);
    }
    if taken < budget {
        // End of input: the last line may have no separator.
        if !partial.is_empty() {
            let text = String::from_utf8_lossy(partial).into_owned();
            partial.clear();
            lines.push(text, opts.case_sensitive);
        }
        return true;
    }
    false
}

/// Split `data` at the separator onto `lines`; an unfinished line waits in
/// `partial`.
fn split_lines(data: &[u8], partial: &mut Vec<u8>, lines: &mut Lines, opts: &Options) {
    let mut rest = data;
    while let Some(at) = rest.iter().position(|&b| b == opts.separator) {
        let text = if partial.is_empty() {
            String::from_utf8_lossy(&rest[..at]).into_owned()
        } else {
            partial.extend_from_slice(&rest[..at]);
            let text = String::from_utf8_lossy(partial).into_owned();
            partial.clear();
            text
        };
        lines.push(text, opts.case_sensitive);
        rest = &rest[at + 1..];
    }
    partial.extend_from_slice(rest);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    fn run(v: &[&str]) -> Options {
        match parse(&args(v)).unwrap() {
            Parsed::Run(opts) => *opts,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn dmenu_and_rofi_options_parse() {
        let o = run(&["-p", "Run:", "-i", "-l", "5", "-m", "1", "-b"]);
        assert_eq!(o.prompt, "Run:");
        assert_eq!(o.lines, Some(5));
        assert_eq!(o.monitor.as_deref(), Some("1"));
        assert!(o.bottom && !o.case_sensitive);
        let o = run(&[
            "-dmenu",
            "-multi-select",
            "-password",
            "-format",
            "i",
            "-selected-row",
            "3",
            "-mesg",
            "hello",
            "-no-custom",
            "-theme-str",
            "window { width: 50%; }",
            "-kb-custom-1",
            "Alt+1",
        ]);
        assert!(o.multi && o.password && o.no_custom);
        assert_eq!(o.format, "i");
        assert_eq!(o.selected_row, Some(3));
        assert_eq!(o.message.as_deref(), Some("hello"));
        let o = run(&[
            "--multi",
            "--index",
            "--prompt=Pick",
            "--select",
            "b",
            "--sep",
            "\\0",
        ]);
        assert!(o.multi);
        assert_eq!(o.format, "i");
        assert_eq!(o.prompt, "Pick");
        assert_eq!(o.select.as_deref(), Some("b"));
        assert_eq!(o.separator, 0);
        // dmenu's look options are accepted and ignored.
        let o = run(&[
            "-fn",
            "monospace:size=10",
            "-nb",
            "#000",
            "-sf",
            "#fff",
            "-f",
        ]);
        assert_eq!(o, Options::default());
        assert_eq!(run(&["-l", "0"]).lines, None);
        assert_eq!(parse(&args(&["-v"])), Ok(Parsed::Version));
        assert_eq!(parse(&args(&["--help"])), Ok(Parsed::Help));
        assert!(parse(&args(&["-p"])).is_err());
        assert!(parse(&args(&["-l", "x"])).is_err());
        assert!(parse(&args(&["--bogus"])).is_err());
        assert!(parse(&args(&["stray"])).is_err());
        assert!(parse(&args(&["--sep", "ab"])).is_err());
    }

    #[test]
    fn the_key_tables_are_sound() {
        for opts in [
            Options::default(),
            Options {
                multi: true,
                ..Options::default()
            },
            Options {
                password: true,
                no_custom: true,
                ..Options::default()
            },
        ] {
            let map = key_table(&opts);
            assert!(map.problems().is_empty(), "{:?}", map.problems());
        }
        let help = stdkeys::help_rows(&key_table(&Options::default()).help());
        assert_eq!(help[0].0, "General");
        assert!(help.iter().any(|(k, _)| k == "?, F1"));
        assert!(help.iter().any(|(k, _)| k == "Ctrl+Enter"));
    }

    #[test]
    fn rofi_formats() {
        assert_eq!(format_output("s", "a b", Some(2), "x"), "a b");
        assert_eq!(format_output("i", "a", Some(2), ""), "2");
        assert_eq!(format_output("d", "a", Some(2), ""), "3");
        assert_eq!(format_output("i", "typed", None, ""), "-1");
        assert_eq!(format_output("q", "it's", Some(0), ""), "'it'\\''s'");
        assert_eq!(format_output("i:s", "a", Some(0), ""), "0:a");
        assert_eq!(format_output("f|F", "a", Some(0), "my q"), "my q|'my q'");
    }

    fn lines(texts: &[&str], case_sensitive: bool) -> Lines {
        let mut lines = Lines::default();
        for t in texts {
            lines.push(t.to_string(), case_sensitive);
        }
        lines
    }

    fn found(lines: &Lines, query: &str, case_sensitive: bool) -> Vec<String> {
        let terms = Terms::new(query, case_sensitive);
        lines
            .search(&terms, 0..lines.len(), 1)
            .into_iter()
            .map(|(_, i)| lines.text[i as usize].clone())
            .collect()
    }

    #[test]
    fn matching_follows_the_launcher_and_keeps_input_order() {
        let l = lines(
            &[
                "Mozilla Firefox",
                "fire",
                "Campfire stories",
                "firefox",
                "f-i-r-e-x",
                "Café crème",
            ],
            false,
        );
        // Exact, then start, then word/inside, then letters in order; equal
        // matches keep the input order.
        assert_eq!(
            found(&l, "fire", false),
            [
                "fire",
                "firefox",
                "Mozilla Firefox",
                "Campfire stories",
                "f-i-r-e-x"
            ]
        );
        // Several terms must all match.
        assert_eq!(found(&l, "moz fox", false), ["Mozilla Firefox"]);
        // Accents are folded, exact text first.
        // (and the letters of "cafe" in order in "Campfire stories" last).
        assert_eq!(found(&l, "cafe", false), ["Café crème", "Campfire stories"]);
        assert_eq!(found(&l, "crème", false), ["Café crème"]);
        // Case-sensitive mode compares the text as it is.
        let sensitive = lines(&["Mozilla Firefox", "fire", "FIRE"], true);
        assert_eq!(found(&sensitive, "Fire", true), ["Mozilla Firefox"]);
        assert!(found(&l, "zzz", false).is_empty());
    }

    #[test]
    fn a_parallel_search_equals_a_serial_one() {
        let texts: Vec<String> = (0..40_000).map(|i| format!("line {i} item")).collect();
        let mut l = Lines::default();
        for t in &texts {
            l.push(t.clone(), false);
        }
        let terms = Terms::new("12", false);
        assert_eq!(
            l.search(&terms, 0..l.len(), 1),
            l.search(&terms, 0..l.len(), 6)
        );
    }

    #[test]
    fn streamed_hits_merge_in_order() {
        let l = lines(&["ab", "xab", "abc", "ab", "zz", "cab"], false);
        let terms = Terms::new("ab", false);
        let whole = l.search(&terms, 0..6, 1);
        let parts = merge(l.search(&terms, 0..3, 1), l.search(&terms, 3..6, 1));
        assert_eq!(whole, parts);
    }

    #[test]
    fn input_splits_on_the_separator_across_reads() {
        let opts = Options::default();
        let mut partial = Vec::new();
        let mut l = Lines::default();
        split_lines(b"one\ntw", &mut partial, &mut l, &opts);
        split_lines(b"o\n\nthr", &mut partial, &mut l, &opts);
        assert_eq!(l.text, ["one", "two", ""]);
        assert_eq!(partial, b"thr");
        let opts = Options {
            separator: 0,
            ..Options::default()
        };
        let mut l = Lines::default();
        partial.clear();
        split_lines(b"a b\0c\nd\0", &mut partial, &mut l, &opts);
        assert_eq!(l.text, ["a b", "c\nd"]);
    }
}

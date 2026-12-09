//! The suite's standard in-app keys, from NIRUKIT (`nirukit::keys`).
//!
//! Every NIRUX app answers the same keys: `?` or F1 shows the keys, Escape
//! closes the top layer (help, a confirmation, then the window), Ctrl+Q and
//! Ctrl+W quit, and Ctrl+F finds. The launcher is a search field first, so
//! two keys of the standard type text here instead: `/` (it starts a file
//! search in the launcher views and is part of paths in `--dmenu`), and `?`
//! once something is typed. Ctrl+F returns to the search field, which is
//! always active.
//!
//! The key tables are `nirukit::keys::Keymap`s (`KeyTable` here, beside the
//! launcher's own X keymap): the keys are looked up in
//! them and the help layer is drawn from them, so the two cannot differ.

use crate::*;
pub(crate) use nirukit::keys::{HelpSection, Keymap as KeyTable, Standard as Std};
pub(crate) use nirukit::shell::KeyEv;

/// The standard actions, for tables that only need these.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Standard {
    Help,
    Close,
    Quit,
    Find,
}

/// Add the standard keys to a table: help, close, quit (Ctrl+Q and Ctrl+W,
/// the launcher has one window) and find, which is Ctrl+F alone here.
pub(crate) fn with_standard<A: Copy + PartialEq>(
    map: KeyTable<A>,
    help: A,
    close: A,
    quit: A,
    find: A,
) -> KeyTable<A> {
    map.standard(Std {
        help,
        close,
        quit: Some(quit),
        close_window: None,
        find: None,
    })
    .section("General")
    .bind("Ctrl+F", find, "Find: back to the search field")
}

/// The table of the standard keys alone.
pub(crate) fn standard_keys() -> KeyTable<Standard> {
    with_standard(
        KeyTable::new(),
        Standard::Help,
        Standard::Close,
        Standard::Quit,
        Standard::Find,
    )
}

/// A row of a documentation table: a standard key, or one of the view's
/// own keys (numbered, so a key listed twice is caught by the test).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Doc {
    Std(Standard),
    Row(u8),
}

struct DocTable {
    map: KeyTable<Doc>,
    next: u8,
}

impl DocTable {
    fn new() -> Self {
        Self {
            map: with_standard(
                KeyTable::new(),
                Doc::Std(Standard::Help),
                Doc::Std(Standard::Close),
                Doc::Std(Standard::Quit),
                Doc::Std(Standard::Find),
            ),
            next: 0,
        }
    }

    fn section(mut self, name: &'static str) -> Self {
        self.map = self.map.section(name);
        self
    }

    fn row(mut self, keys: &str, help: &'static str) -> Self {
        self.map = self.map.bind(keys, Doc::Row(self.next), help);
        self.next += 1;
        self
    }
}

/// The keys the help layer of a launcher view lists. The view's own keys
/// are handled where they always were; this table documents them, and a
/// test checks it reads and lists no key twice.
pub(crate) fn launcher_keys(ui: &crate::ui::Ui) -> KeyTable<Doc> {
    launcher_table(&ui.mode, ui.web_mode, ui.cfg.files.enabled)
}

pub(crate) fn launcher_table(mode: &str, web: bool, files: bool) -> KeyTable<Doc> {
    let t = DocTable::new().section("This view");
    let t = match mode {
        "emoji" => t
            .row("Enter", "Paste the emoji or symbol")
            .row("Shift+Enter", "Copy it instead")
            .row("Tab, Shift+Tab", "Change the skin tone"),
        "files" => t
            .row("Enter", "Open the file")
            .row("Ctrl+Enter", "Open its folder")
            .row("Shift+Enter, Ctrl+C", "Copy its path"),
        "keys" => t
            .row("Enter", "Run what the key does")
            .row("Ctrl+R", "What does a key do? Press it next"),
        "wifi" => t.row("Enter", "Connect or act").row("Ctrl+R", "Scan again"),
        "bar" => t
            .row("Enter", "Turn the module on or off")
            .row("Alt+Up, Alt+Down", "Move the module"),
        "note" => t.row("Enter", "Save the note"),
        "remote" => t
            .row("Enter", "Connect with the row's default kind")
            .row(
                "Ctrl+Enter, Right",
                "Choose: my screen, a monitor, own desktop, edit…",
            )
            .row("Ctrl+R", "Check the machines again"),
        "agent" => t.row("Enter", "Start OpenCode with the prompt"),
        _ if web => t.row("Enter", "Open the search"),
        _ => t.row("Enter", "Open or run the selected row"),
    };
    let t = t.section("Move and edit").row("Up, Down", "Move");
    let t = if mode == "emoji" {
        t
    } else {
        t.row("Tab, Shift+Tab", "Move")
    };
    let t = t
        .row("PgUp, PgDn", "Page")
        .row("Home, End", "First, last row")
        .row("Ctrl+Backspace", "Delete a word");
    let t = if matches!(mode, "apps" | "actions" | "system-actions") {
        let t = t
            .section("Launcher")
            .row("Ctrl+P", "Pin or unpin the row")
            .row("Ctrl+S", "Save an app or command row as a NIRU Action")
            .row(":", "Type : and a name for emoji and symbols");
        // `/` types; the row documents the prefix.
        if files {
            t.row("/", "Type / and a name to find files")
        } else {
            t
        }
    } else {
        t
    };
    t.map
}

/// Ctrl+Q or Ctrl+W: quit a surface that has no other use for them
/// (NIRUPANEL, the overview, window hints).
pub(crate) fn is_quit(syms: &[u32], sym: u32, state: KeyButMask) -> bool {
    standard_keys().lookup(&key_ev(syms, sym, state)) == Some(Standard::Quit)
}

/// The key event NIRUKIT's tables match: `syms` are the keysyms of the
/// pressed key (their first is the key without Shift or AltGr) and `sym`
/// the one the keyboard level and dead keys gave.
pub(crate) fn key_ev(syms: &[u32], sym: u32, state: KeyButMask) -> KeyEv {
    KeyEv {
        sym,
        ctrl: state.contains(KeyButMask::CONTROL),
        shift: state.contains(KeyButMask::SHIFT),
        alt: state.contains(KeyButMask::MOD1),
        logo: state.contains(KeyButMask::MOD4),
        base: syms.first().copied().unwrap_or(sym),
        ch: key_char(sym),
    }
}

/// Whether a key types into the search field instead of being looked up:
/// `/` always, and `?` once the field has text (`field_empty` is false for
/// a password, where `?` is always text).
pub(crate) fn typed_in_field(ev: &KeyEv, field_empty: bool) -> bool {
    if ev.ctrl || ev.alt || ev.logo {
        return false;
    }
    match ev.ch {
        Some('/') => true,
        Some('?') => !field_empty,
        _ => false,
    }
}

/// The help as `(keys, what)` rows with a heading row (`what` empty) per
/// section.
pub(crate) fn help_rows(sections: &[HelpSection]) -> Vec<(String, &'static str)> {
    let mut rows = Vec::new();
    for section in sections {
        rows.push((section.name.to_string(), ""));
        rows.extend(section.rows.iter().cloned());
    }
    rows
}

/// Where the help layer is drawn: below the header, in the list's rows.
pub(crate) struct HelpLayout {
    pub(crate) top: i16,
    pub(crate) row_height: i16,
    pub(crate) padding: i16,
    /// Character columns of the list.
    pub(crate) columns: i16,
    /// Rows the list shows; the help scrolls by `offset` within them.
    pub(crate) rows: usize,
    pub(crate) offset: usize,
}

/// Draw the help layer in the list area: a section heading in the accent
/// colour, then its keys and what they do.
pub(crate) fn draw_help(
    renderer: &mut Renderer,
    c: &RustConnection,
    gc: Gcontext,
    pal: &crate::config::Palette,
    rows: &[(String, &'static str)],
    at: &HelpLayout,
) -> Result<()> {
    let advance = renderer.advance.max(1);
    let key_cols = rows
        .iter()
        .filter(|(_, what)| !what.is_empty())
        .map(|(keys, _)| keys.chars().count())
        .max()
        .unwrap_or(0)
        .min(at.columns.max(2) as usize / 2) as i16;
    for (line, (keys, what)) in rows.iter().skip(at.offset).take(at.rows).enumerate() {
        let y = at.top + line as i16 * at.row_height;
        let baseline = y + at.row_height / 2 + renderer.line_height / 2 - 2;
        if what.is_empty() {
            renderer.line(
                c,
                gc,
                at.padding,
                baseline,
                &truncate(keys, at.columns),
                pal.accent,
                pal.background,
            )?;
            continue;
        }
        renderer.line(
            c,
            gc,
            at.padding,
            baseline,
            &truncate(keys, key_cols.max(1)),
            pal.foreground,
            pal.background,
        )?;
        renderer.line(
            c,
            gc,
            at.padding + (key_cols + 2) * advance,
            baseline,
            &truncate(what, (at.columns - key_cols - 2).max(1)),
            pal.muted,
            pal.background,
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(sym: u32, base: u32, ctrl: bool, shift: bool) -> KeyEv {
        KeyEv {
            sym,
            ctrl,
            shift,
            alt: false,
            logo: false,
            base,
            ch: key_char(sym),
        }
    }

    #[test]
    fn the_standard_keys() {
        let map = standard_keys();
        assert!(map.problems().is_empty(), "{:?}", map.problems());
        let f1 = ev(0xffbe, 0xffbe, false, false);
        assert_eq!(map.lookup(&f1), Some(Standard::Help));
        // `?` is Shift+/ on a US layout and Shift++ on a Swedish one.
        let question = ev(0x3f, 0x2b, false, true);
        assert_eq!(map.lookup(&question), Some(Standard::Help));
        assert!(!typed_in_field(&question, true));
        assert!(typed_in_field(&question, false));
        let esc = ev(0xff1b, 0xff1b, false, false);
        assert_eq!(map.lookup(&esc), Some(Standard::Close));
        assert_eq!(
            map.lookup(&ev(0x71, 0x71, true, false)),
            Some(Standard::Quit)
        );
        assert_eq!(
            map.lookup(&ev(0x77, 0x77, true, false)),
            Some(Standard::Quit)
        );
        assert_eq!(
            map.lookup(&ev(0x66, 0x66, true, false)),
            Some(Standard::Find)
        );
        // Plain letters and `/` are text.
        assert_eq!(map.lookup(&ev(0x71, 0x71, false, false)), None);
        assert!(typed_in_field(&ev(0x2f, 0x37, false, true), true));
        assert_eq!(map.lookup(&ev(0x2f, 0x2f, false, false)), None);
    }

    #[test]
    fn the_launcher_tables_are_sound() {
        // Every view's table reads, and no key means two things.
        for mode in [
            "apps", "emoji", "files", "keys", "wifi", "bar", "note", "agent", "sound",
        ] {
            let map = launcher_table(mode, false, true);
            assert!(map.problems().is_empty(), "{mode}: {:?}", map.problems());
            assert!(!map.help().is_empty());
        }
    }

    #[test]
    fn the_help_lists_the_standard_keys() {
        let rows = help_rows(&standard_keys().help());
        let keys: Vec<&str> = rows.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(
            keys,
            ["General", "?, F1", "Esc", "Ctrl+Q, Ctrl+W", "Ctrl+F"],
            "{rows:?}"
        );
    }
}

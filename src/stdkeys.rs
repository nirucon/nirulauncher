//! The suite's standard in-app keys (NIRUX Phase 5).
//!
//! Every NIRUX app answers the same four keys: `?` or F1 shows the keys,
//! Escape closes the top layer (help, a confirmation, then the window),
//! Ctrl+Q and Ctrl+W quit, and `/` or Ctrl+F finds. A launcher is a search
//! field first, so here `?` opens help only while the field is empty, `/`
//! stays text (it starts a file search in the launcher views and is part of
//! paths in `--dmenu`), and Ctrl+F returns to the search field.
//!
//! This is a local stand-in with the names NIRUKIT's `nirukit::keys` uses
//! for the same table; it can be replaced by the kit's once the launcher
//! moves to a NIRUKIT release that has it.

/// One of the standard keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Standard {
    Help,
    Close,
    Quit,
    Find,
}

pub(crate) const XK_ESCAPE: u32 = 0xff1b;
pub(crate) const XK_F1: u32 = 0xffbe;
const XK_QUESTION: u32 = 0x3f;

/// What a key press means in the standard table, if anything.
///
/// `sym` is the keysym after the keyboard level is applied (`?` is Shift+/
/// or Shift++ on most layouts) and `ctrl` whether Control is held.
/// `field_empty` says the search field has no text, so `?` is not typed.
pub(crate) fn standard(sym: u32, ctrl: bool, field_empty: bool) -> Option<Standard> {
    match sym {
        XK_F1 if !ctrl => Some(Standard::Help),
        XK_QUESTION if !ctrl && field_empty => Some(Standard::Help),
        XK_ESCAPE => Some(Standard::Close),
        // Keysyms of the letters do not depend on Caps Lock here: the
        // keymap gives the lowercase symbol with Control.
        0x71 | 0x51 | 0x77 | 0x57 if ctrl => Some(Standard::Quit),
        0x66 | 0x46 if ctrl => Some(Standard::Find),
        _ => None,
    }
}

/// The rows of the help layer for the standard keys, `(keys, what)`.
pub(crate) const HELP_ROWS: [(&str, &str); 4] = [
    ("F1, ? (empty field)", "Show these keys"),
    ("Esc", "Close the top layer, then the window"),
    ("Ctrl+Q, Ctrl+W", "Quit"),
    ("Ctrl+F, type", "Find: the search field is always active"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_standard_keys() {
        assert_eq!(standard(XK_F1, false, false), Some(Standard::Help));
        assert_eq!(standard(0x3f, false, true), Some(Standard::Help));
        // `?` is text once something is typed.
        assert_eq!(standard(0x3f, false, false), None);
        assert_eq!(standard(XK_ESCAPE, false, false), Some(Standard::Close));
        assert_eq!(standard(0x71, true, false), Some(Standard::Quit));
        assert_eq!(standard(0x77, true, true), Some(Standard::Quit));
        assert_eq!(standard(0x66, true, false), Some(Standard::Find));
        // Plain letters and `/` are text.
        assert_eq!(standard(0x71, false, true), None);
        assert_eq!(standard(0x2f, false, true), None);
    }
}

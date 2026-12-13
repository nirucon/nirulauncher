//! The Modes view: the work modes of NIRUWM's mode engine (Default,
//! Meeting, Focus, Strict focus, Studio, Evening, Present, Game and the
//! custom modes of niruwm's config.toml), read from
//! `niructl mode list --json`, set with `niructl mode set NAME
//! [--minutes N]` and ended with `niructl mode default` (`mode clear` on
//! an older NIRUWM, whose list starts with `normal`).
//!
//! The list comes from NIRUWM, so a new mode in a later NIRUWM shows up
//! here without a launcher release. Nothing is polled: the list is read
//! when the view opens and again after each change made here. An older
//! NIRUWM without the command gets one row that says so.
//!
//! A newer NIRUWM also offers "Save current as this computer's default"
//! (`niructl mode baseline save`, after a confirmation): every mode starts
//! from that default, and Default returns to it.
use crate::*;
use std::sync::Mutex;

/// A mode row: Enter turns it on (or, on the active one, ends it).
pub(crate) const MODE: &str = "modes:mode:";
/// A timer row: Enter steps the minutes for that mode.
pub(crate) const TIMER: &str = "modes:timer:";
/// The row shown when NIRUWM has no mode engine or does not answer.
pub(crate) const UNAVAILABLE: &str = "modes:unavailable";
/// "Save current as this computer's default" (`niructl mode baseline save`).
pub(crate) const BASELINE: &str = "modes:baseline";
/// The main search's rows that set a mode directly.
pub(crate) const SEARCH: &str = "action:mode:";

/// The minutes a timer row steps through; 0 is "no timer".
pub(crate) const MINUTES: [u32; 4] = [0, 25, 50, 90];

/// How long `niructl mode list --json` may take before the view gives up.
const LIST_BUDGET: Duration = Duration::from_millis(1500);

/// The baseline was saved from this launcher (the row then says so).
static BASELINE_SAVED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The minutes chosen per mode while the launcher runs.
static CHOSEN: Mutex<Vec<(String, u32)>> = Mutex::new(Vec::new());

/// One entry of `niructl mode list --json`.
#[derive(Debug, Clone, Default, PartialEq, serde::Deserialize)]
pub(crate) struct Mode {
    pub(crate) name: String,
    #[serde(default)]
    pub(crate) label: String,
    #[serde(default)]
    pub(crate) icon: String,
    #[serde(default)]
    pub(crate) description: String,
    #[serde(default)]
    pub(crate) active: bool,
    #[serde(default)]
    pub(crate) takes_minutes: bool,
    /// The Nirufont icon name (`mode-focus`, `eye-off`, ...), NIRUWM 0.47.
    #[serde(default)]
    pub(crate) nirufont: String,
    /// The mode's default timer from niruwm's config (0 = none).
    #[serde(default)]
    pub(crate) minutes: u32,
    /// A `[[modes.custom]]` mode.
    #[serde(default)]
    pub(crate) custom: bool,
}

/// `default` (NIRUWM 0.47) and `normal` (older) are this computer's own
/// state, the mode every other one returns to.
pub(crate) fn is_default(name: &str) -> bool {
    name == "default" || name == "normal"
}

impl Mode {
    fn title(&self) -> &str {
        if is_default(&self.name) && (self.label.is_empty() || self.label == "Normal") {
            "Default"
        } else if self.label.is_empty() {
            &self.name
        } else {
            &self.label
        }
    }

    /// The timer offered first: the configured one, else 25 minutes for
    /// Focus and Strict focus (a session length), else none.
    pub(crate) fn first_minutes(&self) -> u32 {
        if !self.takes_minutes {
            0
        } else if self.minutes > 0 {
            self.minutes
        } else if matches!(self.name.as_str(), "focus" | "strict") {
            25
        } else {
            0
        }
    }
}

/// Parse the JSON list; entries without a name are skipped.
pub(crate) fn parse_modes(text: &str) -> Option<Vec<Mode>> {
    let modes: Vec<Mode> = serde_json::from_str(text.trim()).ok()?;
    Some(
        modes
            .into_iter()
            .filter(|m| !m.name.trim().is_empty())
            .collect(),
    )
}

/// The minutes chosen for `mode` (0 when none).
pub(crate) fn chosen_minutes(mode: &str) -> u32 {
    CHOSEN
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .iter()
        .find(|(m, _)| m == mode)
        .map_or(0, |(_, n)| *n)
}

/// Give every mode its first timer, unless one was chosen already.
fn seed_minutes(modes: &[Mode]) {
    let mut chosen = CHOSEN.lock().unwrap_or_else(|p| p.into_inner());
    for m in modes.iter().filter(|m| m.takes_minutes) {
        if !chosen.iter().any(|(name, _)| *name == m.name) {
            chosen.push((m.name.clone(), m.first_minutes()));
        }
    }
}

/// The value after `current` in [`MINUTES`]; an unknown one restarts.
pub(crate) fn next_minutes(current: u32) -> u32 {
    let at = MINUTES.iter().position(|m| *m == current);
    MINUTES[at.map_or(0, |i| (i + 1) % MINUTES.len())]
}

fn step_minutes(mode: &str) {
    let next = next_minutes(chosen_minutes(mode));
    let mut chosen = CHOSEN.lock().unwrap_or_else(|p| p.into_inner());
    chosen.retain(|(m, _)| m != mode);
    chosen.push((mode.to_string(), next));
}

fn minutes_text(n: u32) -> String {
    if n == 0 {
        "no timer".into()
    } else {
        format!("{n} min")
    }
}

fn item(key: String, group: &str, name: String, detail: String, keywords: String) -> Item {
    Item {
        key,
        group: group.into(),
        name,
        detail,
        keywords,
        favorite: false,
        target: Target::Info,
    }
}

pub(crate) fn unavailable(detail: String) -> Vec<Item> {
    vec![item(
        UNAVAILABLE.into(),
        "Modes",
        "Modes are not available here".into(),
        detail,
        "modes mode default focus strict meeting evening present studio game".into(),
    )]
}

/// Whether some installed font has every non-ASCII character of `icon`
/// (fontconfig's charset, asked once per character). NIRUWM's mode icons
/// are Material Design glyphs of a Nerd Font; without one they would draw
/// as boxes, so the row shows only the mode's name. Without fc-list the
/// icon is kept.
fn glyphs_installed(icon: &str) -> bool {
    use std::collections::HashMap;
    use std::sync::Mutex;
    static KNOWN: Mutex<Option<HashMap<char, bool>>> = Mutex::new(None);
    if cfg!(test) {
        return true;
    }
    let mut guard = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    let known = guard.get_or_insert_with(HashMap::new);
    icon.chars().filter(|c| !c.is_ascii()).all(|c| {
        *known.entry(c).or_insert_with(|| {
            std::process::Command::new("fc-list")
                .args([&format!(":charset={:x}", u32::from(c)), "file"])
                .stderr(std::process::Stdio::null())
                .output()
                .map(|o| !o.status.success() || !o.stdout.is_empty())
                .unwrap_or(true)
        })
    })
}

/// The Nirufont icon of a mode (`mode-focus`, ...; Solid for the active
/// one), when an installed font has it; else NIRUWM's own glyph is used as
/// before. The icons are two cells wide: the first of the two spaces after
/// it is drawn over.
fn nirufont_icon(m: &Mode) -> Option<char> {
    // The tests keep NIRUWM's glyphs (no font is asked for there).
    mode_icon(m, |c| !cfg!(test) && glyphs_installed(&c.to_string()))
}

fn mode_icon(m: &Mode, installed: impl Fn(char) -> bool) -> Option<char> {
    use nirukit::icons as nf;
    let named = || {
        let name = if is_default(&m.name) {
            "normal"
        } else {
            m.name.as_str()
        };
        nf::by_name(&format!("mode-{name}"))
    };
    let icon = nf::by_name(m.nirufont.trim()).or_else(named)?;
    let icon = if m.active { nf::solid(icon) } else { icon };
    installed(icon).then_some(icon)
}

/// The rows: the active mode first, then the others in NIRUWM's order,
/// then (with a NIRUWM that has baselines) "Save current as this
/// computer's default", then a timer row for each mode that takes minutes.
pub(crate) fn items_from(modes: &[Mode], minutes: &dyn Fn(&str) -> u32) -> Vec<Item> {
    if modes.is_empty() {
        return unavailable("This NIRUWM lists no modes; run nirux update".into());
    }
    let line = |m: &Mode| match nirufont_icon(m) {
        Some(i) => format!("{i}  {}", m.title()),
        None if m.icon.trim().is_empty() || !glyphs_installed(m.icon.trim()) => {
            m.title().to_string()
        }
        None => format!("{}  {}", m.icon.trim(), m.title()),
    };
    let words = |m: &Mode| {
        let extra = if is_default(&m.name) {
            " default normal clear baseline"
        } else if m.custom {
            " custom"
        } else {
            ""
        };
        format!("mode modes {} {} {}{extra}", m.name, m.label, m.description)
    };
    let describe = |m: &Mode| {
        if is_default(&m.name) && m.description.trim().is_empty() {
            "This computer's normal state".to_string()
        } else {
            m.description.clone()
        }
    };
    let mut items = Vec::new();
    let active = modes.iter().find(|m| m.active && !is_default(&m.name));
    if let Some(m) = active {
        items.push(item(
            format!("{MODE}{}", m.name),
            "Active now",
            line(m),
            format!("On · Enter returns to Default · {}", describe(m)),
            words(m),
        ));
    }
    for m in modes.iter().filter(|m| Some(*m) != active) {
        let default_on = is_default(&m.name) && active.is_none();
        let detail = if default_on {
            format!("On · {}", describe(m))
        } else if m.takes_minutes && minutes(&m.name) > 0 {
            format!("{} · {}", minutes_text(minutes(&m.name)), describe(m))
        } else {
            describe(m)
        };
        let group = if default_on {
            "Active now"
        } else if m.custom {
            "Your modes"
        } else {
            "Modes"
        };
        items.push(item(
            format!("{MODE}{}", m.name),
            group,
            line(m),
            detail,
            words(m),
        ));
    }
    // "Active now" stays on top, custom modes after the built-in ones.
    items.sort_by_key(|i| match i.group.as_str() {
        "Active now" => 0,
        "Modes" => 1,
        _ => 2,
    });
    if modes.iter().any(|m| m.name == "default") {
        items.push(Item {
            key: BASELINE.into(),
            group: "Default".into(),
            name: "Save current as this computer's default".into(),
            detail: "Brightness, night light, volume, microphone, power profile and do not disturb as they are now · niructl mode baseline save".into(),
            keywords: "mode default baseline save current normal state standard".into(),
            favorite: false,
            target: Target::Confirm(Action::SaveModeBaseline),
        });
    }
    for m in modes.iter().filter(|m| m.takes_minutes) {
        items.push(item(
            format!("{TIMER}{}", m.name),
            "Timers",
            format!("{} timer: {}", m.title(), minutes_text(minutes(&m.name))),
            "Enter steps: no timer, 25, 50, 90 min".into(),
            format!("mode timer minutes {} {}", m.name, m.label),
        ));
    }
    items
}

fn list() -> std::result::Result<Vec<Mode>, String> {
    match providers::bounded("niructl", &["mode", "list", "--json"], LIST_BUDGET) {
        Some(out) if out.status.success() => parse_modes(&String::from_utf8_lossy(&out.stdout))
            .ok_or_else(|| "This NIRUWM has no mode list yet; run nirux update".to_string()),
        Some(out) => {
            let text = String::from_utf8_lossy(&out.stderr);
            let first = text.lines().next().unwrap_or("").trim();
            Err(
                if first.is_empty() || first.contains("Usage") || first.contains("unknown") {
                    "This NIRUWM has no mode list yet; run nirux update".to_string()
                } else {
                    nirukit::look::could_not(
                        "read the modes",
                        first.trim_start_matches("niructl: "),
                    )
                },
            )
        }
        None => Err(nirukit::look::could_not(
            "read the modes",
            "niructl is missing or did not answer",
        )),
    }
}

pub(crate) fn modes_items() -> Vec<Item> {
    match list() {
        Ok(modes) => {
            seed_minutes(&modes);
            let mut items = items_from(&modes, &chosen_minutes);
            if BASELINE_SAVED.load(std::sync::atomic::Ordering::Relaxed) {
                if let Some(row) = items.iter_mut().find(|i| i.key == BASELINE) {
                    row.detail = format!("Saved · {}", row.detail);
                }
            }
            items
        }
        Err(e) => unavailable(e),
    }
}

/// The `niructl` arguments for Enter on a mode row of `items`, or `None`.
pub(crate) fn enter_args(key: &str, items: &[Item], minutes: u32) -> Option<Vec<String>> {
    let name = key.strip_prefix(MODE)?;
    let row = items.iter().find(|i| i.key == key)?;
    if row.group == "Active now" || is_default(name) {
        // NIRUWM 0.47 names it `mode default`; older ones know `mode clear`.
        let newer = items.iter().any(|i| i.key == format!("{MODE}default"));
        let word = if newer { "default" } else { "clear" };
        return Some(vec!["mode".into(), word.into()]);
    }
    let mut args = vec!["mode".into(), "set".into(), name.to_string()];
    if minutes > 0 && items.iter().any(|i| i.key == format!("{TIMER}{name}")) {
        args.push("--minutes".into());
        args.push(minutes.to_string());
    }
    Some(args)
}

/// The NIRU Actions row that opens this view.
pub(crate) fn action_item() -> Item {
    Item {
        key: "action:modes".into(),
        group: "NIRU Actions".into(),
        name: "Modes".into(),
        detail: "Default, meeting, focus, strict focus, studio, evening, present or game".into(),
        keywords: "modes mode work focus strict meeting evening present presentation studio game default normal dnd timer läge"
            .into(),
        favorite: false,
        target: Target::Mode("modes".into()),
    }
}

/// The main search's rows that set a mode at once (typing "meeting",
/// "focus", "strict" or "evening" offers it). Static, so the first paint
/// asks nothing; `mode clear` and `mode set` work with every NIRUWM that
/// has modes (an older one without a mode says so in its log only).
pub(crate) fn search_rows() -> Vec<Item> {
    let row = |name: &str, title: &str, detail: &str, words: &str, args: &[&str]| Item {
        key: format!("{SEARCH}{name}"),
        group: "NIRU Actions".into(),
        name: title.into(),
        detail: detail.into(),
        keywords: format!("mode work {name} {words}"),
        favorite: false,
        target: Target::Spawn {
            argv: std::iter::once("niructl")
                .chain(args.iter().copied())
                .map(str::to_string)
                .collect(),
            terminal: false,
            path: None,
        },
    };
    vec![
        row(
            "meeting",
            "Meeting mode",
            "Only calls and reminders pop up, microphone on, screen kept awake",
            "möte call teams zoom",
            &["mode", "set", "meeting"],
        ),
        row(
            "focus",
            "Focus mode",
            "25 min · do not disturb, a quieter bar, a little dimmer · other timers in Modes",
            "concentrate fokus pomodoro dnd",
            &["mode", "set", "focus", "--minutes", "25"],
        ),
        row(
            "strict",
            "Strict focus",
            "25 min · everything held, only the clock in the bar · Super+Shift+Escape ends it",
            "deep focus hold fokus",
            &["mode", "set", "strict", "--minutes", "25"],
        ),
        row(
            "evening",
            "Evening mode",
            "Warm night light, dimmer screen, a little quieter",
            "night kväll warm",
            &["mode", "set", "evening"],
        ),
        row(
            "default",
            "Default mode: this computer's normal state",
            "Ends the active mode",
            "normal clear stop end",
            &["mode", "clear"],
        ),
    ]
}

/// The NIRU Actions row that opens NIRULAYOUT.
pub(crate) fn layouts_item() -> Item {
    Item {
        key: "action:layouts".into(),
        group: "NIRU Actions".into(),
        name: "Layouts".into(),
        detail: "Every window layout as a live picture; Enter applies · nirulayout".into(),
        keywords: "layouts layout tile monocle scroll master stack nirulayout arrange windows"
            .into(),
        favorite: false,
        target: Target::Spawn {
            argv: vec!["nirulayout".into()],
            terminal: false,
            path: None,
        },
    }
}

impl Ui {
    /// The confirmed "Save current as this computer's default".
    pub(crate) fn save_mode_baseline(&mut self) -> Result<()> {
        providers::forget();
        let answer = providers::bounded(
            "niructl",
            &["mode", "baseline", "save"],
            Duration::from_secs(10),
        );
        // The answer must not be reused, and the list is read again.
        providers::forget();
        self.error = match answer {
            Some(out) if out.status.success() => {
                BASELINE_SAVED.store(true, std::sync::atomic::Ordering::Relaxed);
                String::new()
            }
            Some(out) => {
                let text = String::from_utf8_lossy(&out.stderr);
                let first = text.lines().next().unwrap_or("").trim().to_string();
                nirukit::look::could_not(
                    "save this computer's default",
                    if first.is_empty() {
                        "niructl mode baseline save failed"
                    } else {
                        first.trim_start_matches("niructl: ")
                    },
                )
            }
            None => nirukit::look::could_not(
                "save this computer's default",
                "niructl is missing or did not answer",
            ),
        };
        self.refresh_modes(BASELINE)
    }

    fn refresh_modes(&mut self, key: &str) -> Result<()> {
        self.items = modes_items();
        self.plain_items = self.items.len();
        self.filtered = filtered_for_mode(&self.items, &self.query, &self.usage, &self.mode);
        self.selected = self
            .filtered
            .iter()
            .position(|&i| self.items[i].key == key)
            .unwrap_or(self.selected)
            .min(self.filtered.len().saturating_sub(1));
        self.reveal_selection();
        self.draw()
    }

    /// Enter on a Modes row. `None` means it was not one.
    pub(crate) fn modes_execute(&mut self, key: &str) -> Result<Option<bool>> {
        if key == UNAVAILABLE {
            return Ok(Some(true));
        }
        if let Some(name) = key.strip_prefix(TIMER) {
            step_minutes(name);
        } else {
            let name = key.strip_prefix(MODE).unwrap_or_default();
            let Some(args) = enter_args(key, &self.items, chosen_minutes(name)) else {
                return Ok(None);
            };
            providers::forget();
            self.error = match Command::new("niructl")
                .args(&args)
                .stdin(Stdio::null())
                .output()
            {
                Ok(out) if out.status.success() => String::new(),
                Ok(out) => {
                    let text = String::from_utf8_lossy(&out.stderr);
                    let first = text.lines().next().unwrap_or("").trim().to_string();
                    nirukit::look::could_not(
                        "change the mode",
                        if first.is_empty() {
                            "niructl mode failed"
                        } else {
                            first.trim_start_matches("niructl: ")
                        },
                    )
                }
                Err(e) => nirukit::look::could_not("change the mode", &e.to_string()),
            };
        }
        self.refresh_modes(key)?;
        Ok(Some(true))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str = r#"[
      {"name":"normal","label":"Normal","icon":"N","description":"No mode","active":false,"takes_minutes":false},
      {"name":"focus","label":"Focus","icon":"F","description":"Do not disturb","active":true,"takes_minutes":true},
      {"name":"meeting","label":"Meeting","icon":"M","description":"Mic and camera check","active":false,"takes_minutes":false},
      {"name":"game","label":"Game","icon":"","description":"Performance","active":false,"takes_minutes":false}
    ]"#;

    #[test]
    fn the_active_mode_comes_first_and_ends_with_enter() {
        let modes = parse_modes(LIST).unwrap();
        let items = items_from(&modes, &|_| 0);
        assert_eq!(items[0].key, "modes:mode:focus");
        assert_eq!(items[0].group, "Active now");
        assert_eq!(items[0].name, "F  Focus");
        assert_eq!(items[1].key, "modes:mode:normal");
        assert!(items.iter().any(|i| i.name == "Game"));
        assert_eq!(items.last().unwrap().key, "modes:timer:focus");
        assert_eq!(
            enter_args("modes:mode:focus", &items, 25)
                .unwrap()
                .join(" "),
            "mode clear"
        );
        assert_eq!(
            enter_args("modes:mode:normal", &items, 0)
                .unwrap()
                .join(" "),
            "mode clear"
        );
        assert_eq!(
            enter_args("modes:mode:meeting", &items, 0)
                .unwrap()
                .join(" "),
            "mode set meeting"
        );
        assert!(enter_args("modes:timer:focus", &items, 0).is_none());
    }

    #[test]
    fn minutes_go_with_modes_that_take_them() {
        let text = LIST.replace("\"active\":true", "\"active\":false");
        let modes = parse_modes(&text).unwrap();
        let items = items_from(&modes, &|m| if m == "focus" { 50 } else { 0 });
        assert_eq!(items[0].key, "modes:mode:normal");
        assert_eq!(items[0].group, "Active now");
        assert_eq!(
            enter_args("modes:mode:focus", &items, 50)
                .unwrap()
                .join(" "),
            "mode set focus --minutes 50"
        );
        assert!(items.iter().any(|i| i.name == "Focus timer: 50 min"));
        // A mode that takes no minutes never gets them.
        assert_eq!(
            enter_args("modes:mode:game", &items, 50).unwrap().join(" "),
            "mode set game"
        );
    }

    /// `niructl mode list --json` of NIRUWM 0.43.0.
    const REAL: &str = r#"[
      {"active":true,"description":"No mode: notifications, power and the screen saver as set","icon":"󰌵","label":"Normal","name":"normal","takes_minutes":false},
      {"active":false,"description":"Do Not Disturb, optionally for a time","icon":"󰒳","label":"Focus","name":"focus","takes_minutes":true},
      {"active":false,"description":"Microphone and camera check, Do Not Disturb, private bar modules hidden, screen kept awake","icon":"󰕧","label":"Meeting","name":"meeting","takes_minutes":true},
      {"active":false,"description":"Presenting: Do Not Disturb, private bar modules hidden, screen kept awake","icon":"󰵝","label":"Present","name":"present","takes_minutes":true},
      {"active":false,"description":"Studio: no screen saver, lock or popups; compositor off; performance; PipeWire buffer. On by itself while a DAW is open","icon":"󰎈","label":"Studio","name":"studio","takes_minutes":false},
      {"active":false,"description":"Performance power profile, Do Not Disturb, screen kept awake","icon":"󰺵","label":"Game","name":"game","takes_minutes":true}
    ]"#;

    #[test]
    fn a_typed_mode_name_picks_the_mode_not_its_timer() {
        let modes = parse_modes(REAL).unwrap();
        assert_eq!(modes.len(), 6);
        let items = items_from(&modes, &|_| 0);
        assert_eq!(items[0].key, "modes:mode:normal");
        let timers = items.iter().filter(|i| i.key.starts_with(TIMER)).count();
        assert_eq!(timers, 4);
        let usage = crate::usage::Usage::default();
        for (typed, key) in [
            ("Focus", "modes:mode:focus"),
            ("meeting", "modes:mode:meeting"),
            ("Present", "modes:mode:present"),
            ("game", "modes:mode:game"),
            ("Studio", "modes:mode:studio"),
            ("focus timer", "modes:timer:focus"),
        ] {
            let order = crate::rank::filtered_for_mode(&items, typed, &usage, "modes");
            assert_eq!(items[order[0]].key, key, "{typed}");
        }
    }

    #[test]
    fn minutes_cycle_and_bad_answers_say_so() {
        assert_eq!(next_minutes(0), 25);
        assert_eq!(next_minutes(90), 0);
        assert_eq!(next_minutes(7), 0);
        assert!(parse_modes("not json").is_none());
        assert!(parse_modes("[]").unwrap().is_empty());
        let rows = items_from(&[], &|_| 0);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].key, UNAVAILABLE);
    }

    #[test]
    fn nirufont_mode_icons_are_used_when_a_font_has_them() {
        use nirukit::icons as nf;
        let mode = |name: &str, active: bool| Mode {
            name: name.into(),
            label: String::new(),
            icon: "F".into(),
            description: String::new(),
            active,
            ..Default::default()
        };
        assert_eq!(
            mode_icon(&mode("focus", false), |_| true),
            Some(nf::MODE_FOCUS)
        );
        assert_eq!(
            mode_icon(&mode("focus", true), |_| true),
            Some(nf::solid(nf::MODE_FOCUS))
        );
        assert_eq!(mode_icon(&mode("focus", false), |_| false), None);
        assert_eq!(mode_icon(&mode("custom", false), |_| true), None);
        // The list's `nirufont` name wins; Default is the old Normal icon.
        let strict = Mode {
            nirufont: "eye-off".into(),
            ..mode("strict", true)
        };
        assert_eq!(
            mode_icon(&strict, |_| true),
            Some(nf::solid(nf::by_name("eye-off").unwrap()))
        );
        assert_eq!(
            mode_icon(&mode("default", false), |_| true),
            Some(nf::MODE_NORMAL)
        );
    }

    /// `niructl mode list --json` of NIRUWM 0.47 (the 0.15.24 contract).
    const NEW: &str = r#"[
      {"name":"default","label":"Default","icon":"D","nirufont":"mode-normal","description":"","active":false,"takes_minutes":false,"minutes":0,"bar":"full","custom":false},
      {"name":"meeting","label":"Meeting","icon":"M","nirufont":"mode-meeting","description":"Calls and reminders only","active":false,"takes_minutes":true,"minutes":0,"bar":"full","custom":false},
      {"name":"focus","label":"Focus","icon":"F","nirufont":"mode-focus","description":"Do not disturb","active":false,"takes_minutes":true,"minutes":0,"bar":"quiet","custom":false},
      {"name":"strict","label":"Strict focus","icon":"S","nirufont":"eye-off","description":"Everything held","active":true,"takes_minutes":true,"minutes":0,"bar":"strict","custom":false},
      {"name":"studio","label":"Studio","icon":"T","nirufont":"mode-studio","description":"DAW","active":false,"takes_minutes":false,"minutes":0,"bar":"full","custom":false},
      {"name":"evening","label":"Evening","icon":"E","nirufont":"night-light","description":"Warm and dim","active":false,"takes_minutes":true,"minutes":0,"bar":"full","custom":false},
      {"name":"present","label":"Present","icon":"P","nirufont":"mode-present","description":"Presenting","active":false,"takes_minutes":true,"minutes":0,"bar":"full","custom":false},
      {"name":"game","label":"Game","icon":"G","nirufont":"mode-game","description":"Performance","active":false,"takes_minutes":true,"minutes":0,"bar":"full","custom":false},
      {"name":"writing","label":"Writing","icon":"W","nirufont":"pen","description":"My own","active":false,"takes_minutes":true,"minutes":45,"bar":"quiet","custom":true}
    ]"#;

    #[test]
    fn the_new_list_returns_to_default_and_offers_the_baseline() {
        let modes = parse_modes(NEW).unwrap();
        assert_eq!(modes.len(), 9);
        let items = items_from(&modes, &|_| 0);
        assert_eq!(items[0].key, "modes:mode:strict");
        assert_eq!(items[0].group, "Active now");
        assert!(items[0].detail.contains("returns to Default"));
        assert_eq!(items[1].key, "modes:mode:default");
        assert_eq!(items[1].name, "D  Default");
        assert_eq!(items[1].detail, "This computer's normal state");
        // Custom modes after the built-in ones, in their own group.
        let writing = items
            .iter()
            .position(|i| i.key == "modes:mode:writing")
            .unwrap();
        let game = items
            .iter()
            .position(|i| i.key == "modes:mode:game")
            .unwrap();
        assert!(writing > game);
        assert_eq!(items[writing].group, "Your modes");
        for (key, args) in [
            ("modes:mode:strict", "mode default"),
            ("modes:mode:default", "mode default"),
            ("modes:mode:evening", "mode set evening"),
        ] {
            assert_eq!(enter_args(key, &items, 0).unwrap().join(" "), args, "{key}");
        }
        assert_eq!(
            enter_args("modes:mode:focus", &items, 50)
                .unwrap()
                .join(" "),
            "mode set focus --minutes 50"
        );
        let baseline = items.iter().find(|i| i.key == BASELINE).unwrap();
        let writing_at = items.iter().position(|i| i.key == "modes:mode:writing");
        let baseline_at = items.iter().position(|i| i.key == BASELINE);
        assert!(baseline_at > writing_at, "after the modes");
        assert!(items[baseline_at.unwrap() + 1].key.starts_with(TIMER));
        assert_eq!(baseline.key, BASELINE);
        assert!(matches!(
            baseline.target,
            Target::Confirm(Action::SaveModeBaseline)
        ));
        assert!(enter_args(BASELINE, &items, 0).is_none());
        // An older list (normal, no default) has no baseline row.
        let old = items_from(&parse_modes(LIST).unwrap(), &|_| 0);
        assert!(old.iter().all(|i| i.key != BASELINE));
    }

    #[test]
    fn focus_and_strict_offer_25_minutes_first() {
        let modes = parse_modes(NEW).unwrap();
        let first = |name: &str| {
            modes
                .iter()
                .find(|m| m.name == name)
                .unwrap()
                .first_minutes()
        };
        assert_eq!(first("focus"), 25);
        assert_eq!(first("strict"), 25);
        assert_eq!(first("meeting"), 0);
        assert_eq!(first("studio"), 0);
        assert_eq!(first("writing"), 45, "the configured timer wins");
        for m in [25, 50, 90] {
            assert!(MINUTES.contains(&m));
        }
    }

    #[test]
    fn typed_mode_names_find_the_new_modes() {
        let modes = parse_modes(NEW).unwrap();
        let items = items_from(&modes, &|_| 25);
        let usage = crate::usage::Usage::default();
        for (typed, key) in [
            ("strict", "modes:mode:strict"),
            ("evening", "modes:mode:evening"),
            ("default", "modes:mode:default"),
            ("normal", "modes:mode:default"),
            ("writing", "modes:mode:writing"),
            ("save default", BASELINE),
        ] {
            let order = crate::rank::filtered_for_mode(&items, typed, &usage, "modes");
            assert_eq!(items[order[0]].key, key, "{typed}");
        }
    }

    #[test]
    fn the_main_search_offers_the_modes() {
        let _env = crate::test_env_lock();
        let items = crate::action_items(&crate::config::Config::default());
        let usage = crate::usage::Usage::default();
        for (typed, key, argv) in [
            ("meeting", "action:mode:meeting", "niructl mode set meeting"),
            (
                "focus",
                "action:mode:focus",
                "niructl mode set focus --minutes 25",
            ),
            (
                "strict",
                "action:mode:strict",
                "niructl mode set strict --minutes 25",
            ),
            ("evening", "action:mode:evening", "niructl mode set evening"),
        ] {
            let order = crate::rank::filtered_for_mode(&items, typed, &usage, "actions");
            let shown: Vec<&str> = order
                .iter()
                .take(8)
                .map(|&i| items[i].key.as_str())
                .collect();
            assert!(shown.contains(&key), "{typed}: {shown:?}");
            let row = items.iter().find(|i| i.key == key).unwrap();
            match &row.target {
                Target::Spawn { argv: a, .. } => assert_eq!(a.join(" "), argv),
                _ => panic!("{key} is not a command"),
            }
        }
    }
}

//! What can be found: the one catalogue the unified view (`--actions`,
//! `Super+Shift+P`), NIRUPANEL (`Super+Space`) and `--find` share, and the
//! one order across kinds of rows (`nirukit::search`).
//!
//! The rows come from the launcher's own sources (apps, windows, actions,
//! key bindings, the manual, the clipboard, Tailscale, files) and from two
//! more read here:
//!
//! - every NIRUSETTINGS setting and list, from its schema files
//!   (`~/.local/share/nirusettings/schema/*.toml`, read directly, no
//!   process); Enter runs `nirusettings --show ID`;
//! - the `nirux` and `niructl` commands of the manual's command reference
//!   (`16-commands.md`); Enter asks once, then runs one in a terminal.

use crate::*;
use nirukit::search::{best_of, Index, Kind, Query, Scored};
use std::path::{Path, PathBuf};

pub(crate) const SETTING_PREFIX: &str = "setting:";
pub(crate) const COMMAND_PREFIX: &str = "command:";
pub(crate) const NOTICE_PREFIX: &str = "notice:";

/// What a row is, from its key and group.
pub(crate) fn kind_of(item: &Item) -> Kind {
    let key = item.key.as_str();
    if key.starts_with(SETTING_PREFIX) {
        Kind::Setting
    } else if key.starts_with(COMMAND_PREFIX) {
        Kind::Command
    } else if key.starts_with(NOTICE_PREFIX) {
        Kind::Notification
    } else if key.starts_with("window:") || matches!(item.target, Target::Focus(_)) {
        Kind::Window
    } else if key.starts_with("clipboard:") {
        Kind::Clip
    } else if key.starts_with("computer:") {
        Kind::Computer
    } else if key.starts_with(crate::modes::manual::MANUAL_PREFIX) {
        Kind::Manual
    } else if key.starts_with(crate::modes::files::KEY_PREFIX) {
        Kind::File
    } else if matches!(item.target, Target::RunKey(_)) {
        Kind::Key
    } else if item.group == "Applications" {
        Kind::App
    } else {
        Kind::Action
    }
}

/// The unified view's order: with an empty field the usual favourites,
/// recent rows and alphabet; while searching the one order across kinds,
/// the same order NIRUPANEL's Top hit and `--find` use.
pub(crate) fn ranked_unified(items: &[Item], query: &str, usage: &usage::Usage) -> Ranked {
    let q = Query::new(query);
    if q.is_empty() {
        return ranked(items, query, usage, true);
    }
    let order = Index::new(items)
        .scored_by(|i| kind_of(&items[i]), &q, usage)
        .into_iter()
        .map(|s| s.index)
        .collect();
    Ranked {
        order,
        recent: 0..0,
    }
}

// --------------------------------------------------------------- settings

/// Where NIRUSETTINGS' schema files are: `$NIRUSETTINGS_SCHEMA_DIR`, else
/// `$XDG_DATA_HOME/nirusettings/schema`.
pub(crate) fn schema_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("NIRUSETTINGS_SCHEMA_DIR") {
        return PathBuf::from(dir);
    }
    let data = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share")
        });
    data.join("nirusettings/schema")
}

/// Every setting and list of the schema files in `dir`, in file order.
pub(crate) fn setting_items_in(dir: &Path) -> Vec<Item> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| p.extension().is_some_and(|x| x == "toml"))
                .collect()
        })
        .unwrap_or_default();
    files.sort();
    let mut items = Vec::new();
    for file in files {
        let Ok(text) = std::fs::read_to_string(&file) else {
            continue;
        };
        items.extend(schema_rows(&text));
    }
    items
}

/// The rows of one schema file.
pub(crate) fn schema_rows(text: &str) -> Vec<Item> {
    let Ok(doc) = text.parse::<toml::Table>() else {
        return Vec::new();
    };
    let s = |t: &toml::Table, k: &str| t.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
    let component = s(&doc, "component");
    let program = s(&doc, "name");
    let mut items = Vec::new();
    // Switches (`switches.toml`): a `nirux` command each, with its own id.
    for row in doc
        .get("switch")
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_table())
    {
        let (id, label) = (s(row, "id"), s(row, "label"));
        let Some((comp, key)) = id.split_once(':') else {
            continue;
        };
        if label.is_empty() {
            continue;
        }
        let (section, group, help) = (s(row, "section"), s(row, "group"), s(row, "help"));
        let detail = if group.is_empty() || group == section {
            format!("{section} · switch")
        } else {
            format!("{section} › {group} · switch")
        };
        items.push(Item {
            key: format!("{SETTING_PREFIX}{id}"),
            group: String::new(),
            name: label,
            detail,
            keywords: format!(
                "settings {} {key} {comp} {HELP_MARK}{help}",
                key.replace(['.', '_', '-'], " ")
            ),
            favorite: false,
            target: Target::Spawn {
                argv: vec!["nirusettings".into(), "--show".into(), id.clone()],
                terminal: false,
                path: None,
            },
        });
    }
    if component.is_empty() {
        return items;
    }
    for (list, noun) in [("setting", ""), ("table", "list")] {
        let Some(rows) = doc.get(list).and_then(|v| v.as_array()) else {
            continue;
        };
        for row in rows.iter().filter_map(|v| v.as_table()) {
            let key = s(row, "key");
            let label = s(row, "label");
            if key.is_empty() || label.is_empty() {
                continue;
            }
            let section = s(row, "section");
            let group = s(row, "group");
            let help = s(row, "help");
            let id = format!("{component}:{key}");
            let mut detail = if group.is_empty() || group == section {
                section.clone()
            } else {
                format!("{section} › {group}")
            };
            if !noun.is_empty() {
                detail.push_str(" · list");
            }
            items.push(Item {
                key: format!("{SETTING_PREFIX}{id}"),
                group: String::new(),
                name: label,
                detail,
                keywords: format!(
                    "settings {} {key} {component} {program}{HELP_MARK}{help}",
                    key.replace(['.', '_'], " ")
                ),
                favorite: false,
                target: Target::Spawn {
                    argv: vec!["nirusettings".into(), "--show".into(), id],
                    terminal: false,
                    path: None,
                },
            });
        }
    }
    items
}

/// NIRUSETTINGS' settings, when its schema files are installed.
pub(crate) fn setting_items() -> Vec<Item> {
    setting_items_in(&schema_dir())
}

/// The id (`component:key`) of a setting row.
pub(crate) fn setting_id(item: &Item) -> Option<&str> {
    item.key.strip_prefix(SETTING_PREFIX)
}

/// Where a setting row's help text starts in its keywords.
const HELP_MARK: char = '\u{1f}';

/// One more line about a setting for the preview: its help text.
pub(crate) fn setting_help(item: &Item) -> String {
    item.keywords
        .split_once(HELP_MARK)
        .map(|(_, help)| help.to_string())
        .unwrap_or_default()
}

// --------------------------------------------------------------- commands

/// The manual directory of the installed release (`nirux manual --path`),
/// asked once per process.
pub(crate) fn manual_dir() -> Option<PathBuf> {
    static DIR: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    DIR.get_or_init(|| {
        if let Some(dir) = std::env::var_os("NIRUX_MANUAL_DIR") {
            return Some(PathBuf::from(dir));
        }
        let out = bounded_output(
            "nirux",
            &["manual", "--path"],
            std::time::Duration::from_millis(1500),
        )?;
        out.status
            .success()
            .then(|| PathBuf::from(String::from_utf8_lossy(&out.stdout).trim()))
    })
    .clone()
}

/// The commands of the manual's command reference: one row per table row
/// whose first cell is a `nirux ...` or `niructl ...` command.
pub(crate) fn commands_from_markdown(text: &str) -> Vec<Item> {
    let mut items = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut section = String::new();
    for line in text.lines() {
        if let Some(h) = line
            .strip_prefix("### ")
            .or_else(|| line.strip_prefix("## "))
        {
            section = h.trim().replace('`', "");
            continue;
        }
        let Some(rest) = line.strip_prefix("| `") else {
            continue;
        };
        let Some((command, rest)) = rest.split_once("` |") else {
            continue;
        };
        let command = command.replace("\\|", "|");
        if !(command.starts_with("nirux ") || command.starts_with("niructl ")) {
            continue;
        }
        if !seen.insert(command.clone()) {
            continue;
        }
        let what: String = rest
            .trim()
            .trim_end_matches('|')
            .trim()
            .chars()
            .filter(|c| *c != '`')
            .collect();
        items.push(Item {
            key: format!("{COMMAND_PREFIX}{command}"),
            group: String::new(),
            name: command.clone(),
            detail: what.clone(),
            keywords: format!("command terminal {section} {what}"),
            favorite: false,
            target: command_target(&command),
        });
    }
    items
}

/// A command with nothing to fill in runs in a terminal that stays open;
/// one with arguments to choose (`HOST`, `[--dry-run]`, `a|b`) is copied.
fn command_target(command: &str) -> Target {
    let fixed = !command.chars().any(|c| matches!(c, '[' | '|' | '<' | '.'))
        && !command
            .split_whitespace()
            .any(|w| w.len() > 1 && w.chars().all(|c| c.is_ascii_uppercase() || c == '_'));
    if fixed {
        Target::Terminal {
            argv: command.split_whitespace().map(str::to_string).collect(),
            hold: true,
        }
    } else {
        Target::Copy(command.to_string())
    }
}

/// The `nirux` and `niructl` commands, from the installed manual.
pub(crate) fn command_items() -> Vec<Item> {
    let Some(dir) = manual_dir() else {
        return Vec::new();
    };
    std::fs::read_to_string(dir.join("16-commands.md"))
        .map(|t| commands_from_markdown(&t))
        .unwrap_or_default()
}

// ---------------------------------------------------------- notifications

/// NIRUNOTIFY's history as rows; Enter opens the notification centre.
pub(crate) fn notice_items(list: &[crate::panel::Notice]) -> Vec<Item> {
    list.iter()
        .enumerate()
        .map(|(k, n)| Item {
            key: format!("{NOTICE_PREFIX}{k}"),
            group: String::new(),
            name: if n.summary.is_empty() {
                n.body.clone()
            } else {
                n.summary.clone()
            },
            detail: n.app.clone(),
            keywords: format!("notification {} {}", n.app, n.body),
            favorite: false,
            target: Target::Spawn {
                argv: vec!["nirunotify".into(), "--center".into()],
                terminal: false,
                path: None,
            },
        })
        .collect()
}

// ------------------------------------------------------------------ --find

/// One source of `--find`: its kind and rows.
pub(crate) struct Source {
    pub(crate) kind: Kind,
    pub(crate) items: Vec<Item>,
    pub(crate) index: Index,
}

impl Source {
    pub(crate) fn new(kind: Kind, items: Vec<Item>) -> Self {
        let index = Index::new(&items);
        Self { kind, items, index }
    }
}

/// The one order across sources (each ranked by the engine, then merged).
pub(crate) fn find(sources: &[Source], query: &str, usage: &usage::Usage) -> Vec<Scored> {
    let q = Query::new(query);
    if q.is_empty() {
        return Vec::new();
    }
    best_of(
        sources
            .iter()
            .map(|s| {
                let mut hits = s.index.scored(s.kind, &q, usage);
                for h in &mut hits {
                    // `index` points into `sources`: kind order is the source order.
                    h.kind = s.kind;
                }
                hits
            })
            .collect(),
    )
}

/// The kinds `--find` reads unless `--kinds` says otherwise. Files and
/// computers ask other programs and are left out unless named.
const FIND_DEFAULT: [Kind; 7] = [
    Kind::App,
    Kind::Setting,
    Kind::Action,
    Kind::Command,
    Kind::Key,
    Kind::Clip,
    Kind::Manual,
];

/// Read the rows of one kind, without a window.
pub(crate) fn load(kind: Kind, cfg: &Config) -> Vec<Item> {
    match kind {
        Kind::App => {
            let mut items = app_items(desktop::discover());
            mark_favorites(&mut items, cfg);
            items
        }
        Kind::Setting => setting_items(),
        Kind::Action => crate::panel::settings_rows(cfg),
        Kind::Command => command_items(),
        Kind::Key => crate::panel::key_rows(),
        Kind::Clip => crate::modes::actions::clipboard_items(),
        Kind::Manual => crate::panel::manual_rows(),
        Kind::Computer => crate::panel::computer_rows(),
        Kind::Notification => crate::panel::notice_rows(),
        Kind::Window => match x11rb::connect(None) {
            Ok((c, screen)) => {
                let root = c.setup().roots[screen].root;
                window_items(&c, root)
            }
            Err(_) => Vec::new(),
        },
        Kind::File => {
            let query = std::env::var("NIRULAUNCHER_FIND_QUERY").unwrap_or_default();
            let cancel = std::sync::atomic::AtomicBool::new(false);
            crate::modes::files::search(&cfg.files, &query, &cancel).items
        }
    }
}

/// `nirulauncher --find QUERY [--json] [--kinds a,b] [--limit N] [--bench]`.
pub(crate) fn find_main(args: &[String]) -> Result<()> {
    let mut query = None;
    let mut json = false;
    let mut bench = false;
    let mut limit = 20usize;
    let mut kinds: Vec<Kind> = FIND_DEFAULT.to_vec();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--json" => json = true,
            "--bench" => bench = true,
            "--limit" => {
                limit = it
                    .next()
                    .and_then(|n| n.parse().ok())
                    .ok_or("--limit needs a number")?
            }
            "--kinds" => {
                let list = it.next().ok_or("--kinds needs a list")?;
                kinds = list
                    .split(',')
                    .map(|k| Kind::from_name(k.trim()).ok_or(format!("no kind {k}")))
                    .collect::<std::result::Result<_, _>>()?;
            }
            q if query.is_none() => query = Some(q.to_string()),
            other => return Err(format!("unexpected {other}").into()),
        }
    }
    let query = query.ok_or("--find needs a query")?;
    // Kinds keep their place in the one order whatever order they were named.
    kinds.sort();
    kinds.dedup();
    std::env::set_var("NIRULAUNCHER_FIND_QUERY", &query);
    let cfg = Config::load()?;
    let usage = load_usage(&cfg);
    let started = Instant::now();
    let sources: Vec<Source> = kinds
        .iter()
        .map(|&k| Source::new(k, load(k, &cfg)))
        .collect();
    let loaded = started.elapsed();
    let ranked_at = Instant::now();
    let hits = find(&sources, &query, &usage);
    let ranked_in = ranked_at.elapsed();
    let by_kind = |k: Kind| sources.iter().find(|s| s.kind == k);
    let rows: Vec<(&'static str, &Item)> = hits
        .iter()
        .take(limit)
        .filter_map(|h| Some((h.kind.name(), by_kind(h.kind)?.items.get(h.index)?)))
        .collect();
    if json {
        let list: Vec<serde_json::Value> = rows
            .iter()
            .map(|(kind, item)| {
                serde_json::json!({
                    "kind": kind,
                    "name": item.name.trim(),
                    "detail": item.detail,
                    "key": item.key,
                })
            })
            .collect();
        println!("{}", serde_json::Value::Array(list));
    } else {
        for (kind, item) in &rows {
            println!(
                "{kind}\t{}\t{}\t{}",
                item.name.trim(),
                item.detail,
                item.key
            );
        }
    }
    if bench {
        let rows: usize = sources.iter().map(|s| s.items.len()).sum();
        eprintln!(
            "nirulauncher: --find read {rows} rows in {:.1} ms, ranked in {:.2} ms, {} matches",
            loaded.as_secs_f64() * 1000.0,
            ranked_in.as_secs_f64() * 1000.0,
            hits.len()
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCHEMA: &str = r#"
format = 1
component = "nirulock"
name = "NIRULOCK"
file = "niruui/lock.toml"

[[setting]]
key = "battery_saver"
type = "bool"
default = false
section = "Lock screen"
group = "Battery"
label = "Battery saver"
help = "A simpler lock screen while on battery."

[[setting]]
key = "clock.size"
type = "int"
default = 3
section = "Lock screen"
group = "Lock screen"
label = "Clock size"
help = "How big the clock is."

[[table]]
key = "scratchpad.slot"
label = "Numbered scratchpads"
help = "Super+Alt+1 to 9."
section = "Window manager"
group = "Scratchpads"
"#;

    #[test]
    fn schema_rows_open_nirusettings_at_the_setting() {
        let rows = schema_rows(SCHEMA);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].key, "setting:nirulock:battery_saver");
        assert_eq!(rows[0].detail, "Lock screen › Battery");
        assert_eq!(rows[1].detail, "Lock screen");
        assert_eq!(rows[2].detail, "Window manager › Scratchpads · list");
        match &rows[0].target {
            Target::Spawn { argv, .. } => {
                assert_eq!(argv, &["nirusettings", "--show", "nirulock:battery_saver"])
            }
            _ => panic!("not a spawn"),
        }
        assert_eq!(kind_of(&rows[0]), Kind::Setting);
        assert_eq!(
            setting_help(&rows[0]),
            "A simpler lock screen while on battery."
        );
        assert!(schema_rows("not toml [").is_empty());
        let switches = schema_rows(
            "format = 1\n[[switch]]\nid = \"nirux:autoupdate\"\nsection = \"System\"\n\
             group = \"Updates\"\nlabel = \"Nightly update\"\nhelp = \"At night.\"\n\
             status = [\"nirux\"]\non_when = [\"x\"]\non = [\"nirux\"]\noff = [\"nirux\"]\n",
        );
        assert_eq!(switches.len(), 1);
        assert_eq!(switches[0].key, "setting:nirux:autoupdate");
        assert_eq!(switches[0].detail, "System › Updates · switch");
        assert_eq!(setting_help(&switches[0]), "At night.");
        // Found by the label, the key and the help text.
        let usage = usage::Usage::default();
        assert_eq!(ranked(&rows, "battery", &usage, false).order[0], 0);
        assert_eq!(ranked(&rows, "clock size", &usage, false).order, [1]);
        assert_eq!(ranked(&rows, "simpler", &usage, false).order, [0]);
    }

    #[test]
    fn commands_come_from_the_command_reference() {
        let md = "## nirux\n\n### Install and update\n\n| Command | What it does |\n|---|---|\n\
| `nirux update [OPTIONS]` | Update to the newest release |\n\
| `nirux rollback` | Switch back to the previous program generation |\n\
| `nirux checkup last\\|status` | The latest report |\n\
| `nirux fleet update HOST...` | Update other machines |\n\
| `Super+T` | not a command |\n\
| `nirux rollback` | twice |\n";
        let rows = commands_from_markdown(md);
        let names: Vec<&str> = rows.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "nirux update [OPTIONS]",
                "nirux rollback",
                "nirux checkup last|status",
                "nirux fleet update HOST..."
            ]
        );
        assert!(
            matches!(&rows[1].target, Target::Terminal { argv, hold: true } if argv == &["nirux", "rollback"])
        );
        assert!(matches!(&rows[0].target, Target::Copy(_)));
        assert!(matches!(&rows[2].target, Target::Copy(_)));
        assert!(matches!(&rows[3].target, Target::Copy(_)));
        assert_eq!(kind_of(&rows[0]), Kind::Command);
        assert!(rows[1].keywords.contains("Install and update"));
    }

    #[test]
    fn the_real_command_reference_parses() {
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../nirux-p8a/docs/manual/16-commands.md");
        let Ok(text) = std::fs::read_to_string(path) else {
            return; // only where the NIRUX repository sits beside this one
        };
        let rows = commands_from_markdown(&text);
        assert!(rows.len() > 50, "{} commands", rows.len());
        assert!(rows.iter().any(|r| r.name == "nirux rollback"));
    }

    #[test]
    fn kinds_follow_keys_and_targets() {
        let row = |key: &str, group: &str, target: Target| Item {
            key: key.into(),
            group: group.into(),
            name: "x".into(),
            detail: String::new(),
            keywords: String::new(),
            favorite: false,
            target,
        };
        assert_eq!(
            kind_of(&row("firefox.desktop", "Applications", Target::Info)),
            Kind::App
        );
        assert_eq!(
            kind_of(&row("window:5", "Workspace 1", Target::Focus(5))),
            Kind::Window
        );
        assert_eq!(
            kind_of(&row("clipboard:3", "Clipboard", Target::Info)),
            Kind::Clip
        );
        assert_eq!(
            kind_of(&row("k", "Keys", Target::RunKey("super+t".into()))),
            Kind::Key
        );
        assert_eq!(
            kind_of(&row("action:emoji", "NIRU Actions", Target::Info)),
            Kind::Action
        );
        assert_eq!(kind_of(&row("manual:05#x", "", Target::Info)), Kind::Manual);
    }

    #[test]
    fn the_unified_order_puts_an_app_before_an_equal_setting() {
        let row = |key: &str, group: &str, name: &str| Item {
            key: key.into(),
            group: group.into(),
            name: name.into(),
            detail: String::new(),
            keywords: String::new(),
            favorite: false,
            target: Target::Info,
        };
        let items = vec![
            row("setting:niruwm:terminal", "", "Terminal"),
            row("kitty.desktop", "Applications", "Terminal"),
            row("setting:niruwm:gap", "", "Gap"),
        ];
        let usage = usage::Usage::default();
        let order = ranked_unified(&items, "terminal", &usage).order;
        assert_eq!(order, [1, 0]);
        assert_eq!(ranked_unified(&items, "gap", &usage).order, [2]);
        // The same answer from separate sources merged by `find`.
        let sources = vec![
            Source::new(Kind::App, vec![items[1].clone()]),
            Source::new(Kind::Setting, vec![items[0].clone(), items[2].clone()]),
        ];
        let hits = find(&sources, "terminal", &usage);
        assert_eq!((hits[0].kind, hits[0].index), (Kind::App, 0));
        assert_eq!((hits[1].kind, hits[1].index), (Kind::Setting, 0));
    }
}

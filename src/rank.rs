//! Ranking: matching rows against a query, favourites and launch history.

use crate::*;

pub(crate) fn usage_path() -> std::path::PathBuf {
    usage::path()
}

/// The history used for ranking, or none when `rank_by_usage = false`.
pub(crate) fn load_usage(cfg: &Config) -> usage::Usage {
    if cfg.rank_by_usage {
        usage::load()
    } else {
        usage::Usage::default()
    }
}

pub(crate) fn record_usage(key: &str) {
    usage::record(key);
}

pub(crate) fn favorites_path() -> std::path::PathBuf {
    usage_path().with_file_name("favorites.tsv")
}

pub(crate) fn removed_favorites_path() -> std::path::PathBuf {
    usage_path().with_file_name("favorites-removed.tsv")
}

pub(crate) fn load_removed_favorites() -> Vec<String> {
    std::fs::read_to_string(removed_favorites_path())
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect()
}

pub(crate) fn save_removed_favorites(keys: &[String]) {
    let path = removed_favorites_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let text: String = keys.iter().map(|key| format!("{key}\n")).collect();
    let _ = std::fs::write(path, text);
}

pub(crate) fn load_runtime_favorites() -> Vec<String> {
    std::fs::read_to_string(favorites_path())
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .take(5)
        .map(str::to_string)
        .collect()
}

pub(crate) fn save_runtime_favorites(keys: &[String]) {
    let path = favorites_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let text: String = keys.iter().take(5).map(|key| format!("{key}\n")).collect();
    let _ = std::fs::write(path, text);
}

pub(crate) use nirukit::search::{term_rank, Highlight};

impl nirukit::search::Entry for Item {
    fn key(&self) -> &str {
        &self.key
    }
    fn fields(&self) -> nirukit::search::Fields {
        nirukit::search::Fields::new(
            &self.name,
            &self.label(),
            &self.group,
            &self.detail,
            &self.keywords,
        )
    }
    fn favorite(&self) -> bool {
        self.favorite
    }
}

/// Where each query term matched a row (`nirukit::search::highlight` on the
/// row's label, keywords and detail).
pub(crate) fn highlight(item: &Item, query: &str) -> Highlight {
    nirukit::search::highlight(&item.label(), &item.keywords, &item.detail, query)
}

pub(crate) use nirukit::search::Ranked;

#[cfg(test)]
pub(crate) fn filtered(items: &[Item], query: &str, usage: &usage::Usage) -> Vec<usize> {
    ranked(items, query, usage, false).order
}

/// Order rows for a query with the suite's engine (`nirukit::search`).
///
/// Favourites come first. While searching, the text match decides; launch
/// frecency only orders rows whose match is equally good, so a better match
/// always beats a frequently used row. With an empty query and `recent`, the
/// most recently launched rows (up to five) follow the favourites, then the
/// rest alphabetically.
pub(crate) fn ranked(items: &[Item], query: &str, usage: &usage::Usage, recent: bool) -> Ranked {
    nirukit::search::rank(items, query, usage, recent)
}

pub(crate) fn system_action_priority(group: &str) -> u8 {
    match group {
        "NIRU Actions" => 0,
        "Work contexts" => 1,
        "Saved actions" => 2,
        "Diagnostics" => 3,
        "System" => 4,
        "Audio" => 5,
        "Display" => 6,
        "Layouts" => 7,
        "Appearance" => 8,
        "Settings" | "NIRUX Settings" => 9,
        "Recipes" => 10,
        "Power" => 11,
        "Shortcuts" => 12,
        "Themes" => 13,
        "Wallpaper" => 14,
        "Workspaces" => 15,
        _ => 16,
    }
}

pub(crate) fn filtered_for_mode(
    items: &[Item],
    query: &str,
    usage: &usage::Usage,
    mode: &str,
) -> Vec<usize> {
    ranked_for_mode(items, query, usage, mode).order
}

/// Views whose empty query shows recently launched rows.
pub(crate) fn shows_recent(mode: &str) -> bool {
    matches!(mode, "apps" | "actions")
}

pub(crate) fn ranked_for_mode(
    items: &[Item],
    query: &str,
    usage: &usage::Usage,
    mode: &str,
) -> Ranked {
    if mode == "agent" {
        // The query is the prompt, not a filter. Keeping the row selected
        // makes Enter predictable while the user types.
        return Ranked {
            order: (0..items.len()).collect(),
            recent: 0..0,
        };
    }
    if mode.starts_with(crate::modes::remote::MENU) && !query.trim().is_empty() {
        // A search finds choices; the heading row only says what they are for.
        let mut base = ranked(items, query, usage, false);
        base.order
            .retain(|&i| !crate::modes::keys::is_heading(&items[i]));
        return base;
    }
    if (mode.starts_with(crate::modes::actions::DISCORD_MODE)
        || mode.starts_with(crate::modes::clip::CLIP_INPUTS_MODE)
        || mode.starts_with(crate::modes::remote::MENU))
        && query.trim().is_empty()
    {
        // The Discord preview reads top to bottom: target, content, text,
        // then Send and Cancel. Ranking must not reorder it.
        return Ranked {
            order: (0..items.len()).collect(),
            recent: 0..0,
        };
    }
    if matches!(
        mode,
        "keys"
            | "emoji"
            | "colors"
            | "manual"
            | "bar"
            | "screensaver"
            | "demos"
            | "modes"
            | "remote"
    ) && query.trim().is_empty()
    {
        // Grouped in NIRUWM's order, recents first, newest color first; the
        // bar's modules in the order they sit on the bar.
        return Ranked {
            order: (0..items.len()).collect(),
            recent: 0..0,
        };
    }
    if mode == "modes" {
        // NIRUWM puts an icon before every mode's label and gives most modes
        // a timer row whose name starts with the label, so typing a mode's
        // name would rank its timer first. Mode rows go before timer rows
        // and the "save as default" row; "focus timer" still finds only
        // the timer.
        let mut base = ranked(items, query, usage, false);
        base.order.sort_by_key(|&i| {
            let key = &items[i].key;
            key.starts_with(crate::modes::workmodes::TIMER)
                || key == crate::modes::workmodes::BASELINE
        });
        return base;
    }
    if mode == "emoji" {
        return Ranked {
            order: crate::modes::emoji::emoji_ranked(items, query),
            recent: 0..0,
        };
    }
    if mode == "keys" {
        let mut base = ranked(items, query, usage, false);
        base.order
            .retain(|&i| !crate::modes::keys::is_heading(&items[i]));
        let order = match crate::modes::keys::typed_combo(query) {
            Some((mods, sym)) => crate::modes::keys::exact_first(
                items,
                &crate::modes::keys::token(mods, sym),
                base.order,
            ),
            None => base.order,
        };
        return Ranked {
            order,
            recent: 0..0,
        };
    }
    if mode == "actions" && !query.trim().is_empty() {
        // The unified view: the one order across kinds (`catalog`).
        return crate::catalog::ranked_unified(items, query, usage);
    }
    if mode == "system-actions" && query.trim().is_empty() {
        let mut order: Vec<usize> = (0..items.len()).collect();
        order.sort_by_key(|index| {
            (
                system_action_priority(&items[*index].group),
                items[*index].label().to_lowercase(),
            )
        });
        Ranked {
            order,
            recent: 0..0,
        }
    } else {
        ranked(items, query, usage, shows_recent(mode))
    }
}

/// Place the intent rows (appended after the plain rows) before every ordinary
/// search result.
pub(crate) fn intent_first_order(
    base_len: usize,
    intent_count: usize,
    base_order: Vec<usize>,
) -> Vec<usize> {
    if intent_count == 0 {
        return base_order;
    }
    (base_len..base_len + intent_count)
        .chain(base_order)
        .collect()
}

/// Mark configured and runtime favourites, then keep the first five by label.
pub(crate) fn mark_favorites(items: &mut [Item], cfg: &Config) {
    let runtime_favorites = load_runtime_favorites();
    let removed_favorites = load_removed_favorites();
    for item in items.iter_mut() {
        let configured = cfg.favorites.iter().any(|favorite| {
            favorite == &item.key
                || favorite.eq_ignore_ascii_case(&item.name)
                || favorite == &item.label()
        });
        item.favorite =
            (item.favorite || configured || runtime_favorites.iter().any(|key| key == &item.key))
                && !removed_favorites.iter().any(|key| key == &item.key);
    }
    let mut favorite_items: Vec<usize> = items
        .iter()
        .enumerate()
        .filter(|(_, item)| item.favorite)
        .map(|(index, _)| index)
        .collect();
    favorite_items.sort_by_key(|index| items[*index].label().to_lowercase());
    for index in favorite_items.into_iter().skip(5) {
        items[index].favorite = false;
    }
}

#[cfg(test)]
mod favourite_tests {

    fn searchable(key: &str, group: &str, name: &str) -> crate::Item {
        crate::Item {
            key: key.into(),
            group: group.into(),
            name: name.into(),
            detail: String::new(),
            keywords: String::new(),
            favorite: false,
            target: crate::Target::Confirm(crate::Action::Logout),
        }
    }

    #[test]
    fn favourites_and_local_recency_order_the_results() {
        let mut items = vec![
            searchable("a", "Applications", "Alpha"),
            searchable("b", "Applications", "Beta"),
            searchable("c", "Applications", "Gamma"),
        ];
        items[1].favorite = true;
        let usage = crate::usage::Usage::from_rows([("c", 20), ("a", 10)], 30);
        let order = crate::filtered(&items, "", &usage);
        assert_eq!(order, vec![1, 0, 2], "favourites first, then alphabetical");
    }

    #[test]
    fn group_names_are_searchable() {
        let items = vec![searchable("w1", "Windows", "Editor")];
        let usage = crate::usage::Usage::default();
        assert_eq!(crate::filtered(&items, "windows", &usage), vec![0]);
        assert_eq!(crate::filtered(&items, "editor", &usage), vec![0]);
        assert!(crate::filtered(&items, "missing", &usage).is_empty());
    }
}

#[cfg(test)]
mod search_tests {
    use crate::{filtered, Item, Target};

    const DAY: u64 = 86_400;

    fn row(group: &str, name: &str, detail: &str) -> Item {
        Item {
            key: format!("{group}:{name}"),
            group: group.into(),
            name: name.into(),
            detail: detail.into(),
            keywords: String::new(),
            favorite: false,
            target: Target::Info,
        }
    }

    fn names(items: &[Item], order: &[usize]) -> Vec<String> {
        order.iter().map(|&i| items[i].name.clone()).collect()
    }

    #[test]
    fn the_matched_part_of_a_row_is_highlighted() {
        let item = row("Applications", "Firefox", "Web browser");
        // "Applications · Firefox": the name starts at column 15.
        let found = crate::highlight(&item, "fire");
        assert_eq!(found.positions, vec![15, 16, 17, 18]);
        assert_eq!(found.keyword, None);
        // A word start wins over an earlier inner match.
        let item = row("", "Spotify Spot", "");
        assert_eq!(crate::highlight(&item, "spot").positions, vec![0, 1, 2, 3]);
        // A subsequence shows each matched letter.
        let item = row("", "Thunderbird", "");
        assert_eq!(crate::highlight(&item, "tbd").positions, vec![0, 7, 10]);
        // Folded: e marks É.
        let item = row("", "Écran", "");
        assert_eq!(crate::highlight(&item, "ecr").positions, vec![0, 1, 2]);
        // Only a keyword matched: name the keyword, underline nothing.
        let mut item = row("Applications", "Kitty", "kitty.desktop");
        item.keywords = "terminal shell tty".into();
        let found = crate::highlight(&item, "shell");
        assert!(found.positions.is_empty());
        assert_eq!(found.keyword.as_deref(), Some("shell"));
        let item = row("Audio", "Volume +5%", "Raise the default output volume");
        assert_eq!(
            crate::highlight(&item, "raise").keyword.as_deref(),
            Some("Raise")
        );
    }

    #[test]
    fn matching_ignores_diacritics_but_ranks_exact_text_first() {
        let items = vec![
            row("Applications", "Écran", "screen.desktop"),
            row("Applications", "Ecrin", "case.desktop"),
            row("Applications", "Skärmläsare", "orca.desktop"),
            row("Applications", "Café", "cafe.desktop"),
        ];
        let usage = crate::usage::Usage::default();
        // A plain e finds É and é.
        assert_eq!(
            names(&items, &filtered(&items, "ecr", &usage)),
            ["Ecrin", "Écran"]
        );
        assert_eq!(names(&items, &filtered(&items, "cafe", &usage)), ["Café"]);
        // a matches ä, and the Swedish spelling still matches exactly.
        assert_eq!(
            names(&items, &filtered(&items, "skarm", &usage)),
            ["Skärmläsare"]
        );
        assert_eq!(
            names(&items, &filtered(&items, "skärm", &usage)),
            ["Skärmläsare"]
        );
        // é typed with a dead key ranks the exact É row first.
        assert_eq!(
            names(&items, &filtered(&items, "écr", &usage)),
            ["Écran", "Ecrin"]
        );
    }

    #[test]
    fn frecency_orders_equal_matches_while_searching() {
        let items = vec![
            row("Applications", "Files", "files.desktop"),
            row("Applications", "Firefox", "firefox.desktop"),
            row("Applications", "Fish", "fish.desktop"),
        ];
        let now = 50 * DAY;
        let usage = crate::usage::Usage::from_rows(
            [
                ("Applications:Firefox", now - DAY),
                ("Applications:Firefox", now - 2 * DAY),
                ("Applications:Fish", now - 40 * DAY),
            ],
            now,
        );
        // All three are prefix matches: daily Firefox, then the old Fish, then
        // the never used Files.
        let order = filtered(&items, "fi", &usage);
        assert_eq!(names(&items, &order), ["Firefox", "Fish", "Files"]);
        // Without history the shorter name wins the tie, as before.
        let order = filtered(&items, "fi", &crate::usage::Usage::default());
        assert_eq!(names(&items, &order), ["Fish", "Files", "Firefox"]);
    }

    #[test]
    fn a_better_text_match_beats_more_frequent_use() {
        let items = vec![
            row("Applications", "Terminal", "kitty.desktop"),
            row("Applications", "Kitty", "kitty.desktop"),
            row("Applications", "Kit builder", "kit.desktop"),
        ];
        let now = 50 * DAY;
        let rows: Vec<(&str, u64)> = (0..30)
            .map(|day| ("Applications:Kit builder", now - day * 3600))
            .collect();
        let usage = crate::usage::Usage::from_rows(rows, now);
        // "kitty" is an exact name for Kitty; the heavily used row only has a
        // prefix-free partial match and must stay behind it.
        let order = filtered(&items, "kitty", &usage);
        assert_eq!(names(&items, &order)[0], "Kitty");
        // An exact name beats a frequently used prefix match.
        let items = vec![
            row("Applications", "Code", "code.desktop"),
            row("Applications", "Codeblocks", "cb.desktop"),
        ];
        let rows: Vec<(&str, u64)> = (0..30)
            .map(|hour| ("Applications:Codeblocks", now - hour * 3600))
            .collect();
        let usage = crate::usage::Usage::from_rows(rows, now);
        assert_eq!(names(&items, &filtered(&items, "code", &usage))[0], "Code");
    }

    #[test]
    fn an_empty_query_shows_recent_rows_after_the_favourites() {
        let mut items: Vec<Item> = [
            "Alpha", "Beta", "Gamma", "Delta", "Echo", "Foxtrot", "Golf", "Hotel",
        ]
        .iter()
        .map(|name| row("Applications", name, ""))
        .collect();
        items[7].favorite = true; // Hotel
        let now = 50 * DAY;
        let rows: Vec<(&str, u64)> = [
            ("Applications:Golf", 10),
            ("Applications:Foxtrot", 9),
            ("Applications:Echo", 8),
            ("Applications:Delta", 7),
            ("Applications:Gamma", 6),
            ("Applications:Beta", 5),
            ("Applications:Hotel", 11),
        ]
        .into_iter()
        .map(|(key, offset)| (key, now - DAY + offset))
        .collect();
        let usage = crate::usage::Usage::from_rows(rows, now);
        let ranked = crate::ranked(&items, "", &usage, true);
        assert_eq!(
            names(&items, &ranked.order),
            ["Hotel", "Golf", "Foxtrot", "Echo", "Delta", "Gamma", "Alpha", "Beta"],
            "favourite, five recent (newest first), then the rest alphabetically"
        );
        assert_eq!(ranked.recent, 1..6);
        // Searching drops the recent block; views without it stay alphabetical.
        assert!(crate::ranked(&items, "a", &usage, true).recent.is_empty());
        assert!(crate::ranked(&items, "", &usage, false).recent.is_empty());
        assert!(crate::shows_recent("apps") && crate::shows_recent("actions"));
        assert!(!crate::shows_recent("sound") && !crate::shows_recent("settings"));
    }

    /// A row is found by its group name, because the group is part of what the
    /// list calls it. Several groups rely on this instead of repeating the
    /// word in every row's name.
    #[test]
    fn an_empty_query_stays_alphabetical_not_shortest_first() {
        let items = vec![
            row("Applications", "Zeta", "z.desktop"),
            row("Applications", "Alpha", "a.desktop"),
        ];
        let usage = crate::usage::Usage::default();
        let order = filtered(&items, "", &usage);
        let names: Vec<&str> = order.iter().map(|&i| items[i].name.as_str()).collect();
        assert_eq!(names, ["Alpha", "Zeta"]);
    }

    #[test]
    fn a_row_is_found_by_its_group_name() {
        let items = vec![
            row("Appearance", "Compositor", "Toggle transparency"),
            row("Files", "Backup", "Copy to a disk"),
        ];
        let usage = crate::usage::Usage::default();
        let hits: Vec<&str> = filtered(&items, "appearance", &usage)
            .into_iter()
            .map(|i| items[i].name.as_str())
            .collect();
        assert_eq!(hits, ["Compositor"]);
    }

    /// Within one rank a shorter label is the closer match and sorts first.
    #[test]
    fn a_closer_match_sorts_before_a_longer_one() {
        let items = vec![
            row("Wallpaper", "Wallpaper wallpaper wallpaper", "x"),
            row("Wallpaper", "Wallpaper", "y"),
        ];
        let usage = crate::usage::Usage::default();
        let order = filtered(&items, "wallpaper", &usage);
        assert_eq!(
            items[order[0]].name, "Wallpaper",
            "the shorter label is the closer match"
        );
    }

    #[test]
    fn multiword_keyword_and_fuzzy_matching() {
        let mut firefox = row("Applications", "Firefox", "firefox.desktop");
        firefox.keywords = "web browser internet".into();
        let items = vec![firefox, row("Applications", "Files", "files.desktop")];
        let usage = crate::usage::Usage::default();
        assert_eq!(filtered(&items, "web browser", &usage), vec![0]);
        assert_eq!(filtered(&items, "firfox", &usage), vec![0]);
        assert!(filtered(&items, "web files", &usage).is_empty());
    }
}

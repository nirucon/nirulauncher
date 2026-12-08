//! Local launch history and its frecency score.
//!
//! `usage.tsv` keeps one `key<TAB>unix-seconds` row per launch, oldest first,
//! capped at [`MAX_ROWS`]. The format is the one 0.2.x wrote (one row per key
//! then), so either version reads the other's file: an older launcher keeps
//! the last row of each key, which is the newest launch.

use std::path::{Path, PathBuf};

#[cfg(test)]
pub use nirukit::search::MAX_USAGE_ROWS as MAX_ROWS;
pub use nirukit::search::{now, Usage};

pub fn path() -> PathBuf {
    let base = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/state")
        });
    base.join("nirulauncher/usage.tsv")
}

/// Parse rows, skipping anything that is not `key<TAB>number`.
#[cfg(test)]
pub fn parse(text: &str) -> Vec<(String, u64)> {
    nirukit::search::parse_usage(text)
}

pub fn load() -> Usage {
    load_from(&path(), now())
}

pub fn load_from(path: &Path, now: u64) -> Usage {
    nirukit::search::load_usage(path, now)
}

/// Append one launch and keep the newest [`MAX_ROWS`] rows, oldest first.
pub fn record(key: &str) {
    record_at(&path(), key, now());
}

pub fn record_at(path: &Path, key: &str, now: u64) {
    nirukit::search::record_usage(path, key, now)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    const DAY: u64 = 86_400;

    #[test]
    fn recent_and_frequent_launches_score_higher() {
        let now = 100 * DAY;
        let rows = [
            ("daily", now - DAY),
            ("daily", now - 2 * DAY),
            ("daily", now - 3 * DAY),
            ("old", now - 60 * DAY),
            ("old", now - 61 * DAY),
            ("old", now - 62 * DAY),
            ("old", now - 63 * DAY),
            ("once", now - DAY),
        ];
        let usage = Usage::from_rows(rows, now);
        assert!(usage.score("daily") > usage.score("once"));
        assert!(usage.score("once") > usage.score("old"), "weeks of decay");
        assert_eq!(usage.score("never"), 0);
        assert_eq!(usage.last("daily"), Some(now - DAY));
    }

    #[test]
    fn the_file_is_capped_and_reads_the_old_format() {
        let dir = std::env::temp_dir().join(format!("nl-usage-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("usage.tsv");
        // 0.2.78 wrote one row per key, newest first.
        std::fs::write(&file, "b.desktop\t200\na.desktop\t100\nbroken line\n").unwrap();
        let usage = load_from(&file, 300);
        assert_eq!(usage.last("b.desktop"), Some(200));
        assert_eq!(usage.last("a.desktop"), Some(100));
        for i in 0..(MAX_ROWS + 20) {
            record_at(&file, "c.desktop", 1000 + i as u64);
        }
        let rows = parse(&std::fs::read_to_string(&file).unwrap());
        assert_eq!(rows.len(), MAX_ROWS);
        assert!(
            rows.windows(2).all(|pair| pair[0].1 <= pair[1].1),
            "oldest first"
        );
        assert_eq!(rows.last().unwrap().1, 1000 + MAX_ROWS as u64 + 19);
        // An older reader keeps the last row of a key: the newest launch.
        let mut old_reader = HashMap::new();
        for (key, stamp) in &rows {
            old_reader.insert(key.clone(), *stamp);
        }
        assert_eq!(old_reader["c.desktop"], 1000 + MAX_ROWS as u64 + 19);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

//! The Remote view (`nirulauncher --remote`): NIRUREMOTE's saved connections,
//! grouped, then the tailnet's machines with the state NIRUREMOTE reports for
//! each, and the kinds of session they offer.
//!
//! The launcher stays a thin UI over the `niruremote` CLI: it never runs SSH,
//! RDP or VNC itself, never stores a password and never decides on its own
//! whether a machine is ready.
//!
//! - The rows the last open showed are cached
//!   (`$XDG_CACHE_HOME/nirulauncher/remote.json`) and painted at once; then
//!   `niruremote connections --json` and `niruremote peers --json` (its own
//!   cache, no network) replace them, and `niruremote peers --refresh --json`
//!   (bounded SSH probes) runs in the background and replaces them again.
//! - Enter connects with the row's default kind; Ctrl+Enter, Shift+Enter or
//!   Right opens the row's choices: my screen (and a monitor), own desktop,
//!   RDP, VNC, SSH, edit, remove, save, copy the address.
//! - Add and edit is a short form in the query line. A password is typed
//!   masked, kept in memory only and handed to `niruremote connections add
//!   … --password-stdin` on standard input; NIRUREMOTE puts it in the Secret
//!   Service (the login keyring). Nothing about it is written by the launcher.
use crate::*;
use std::sync::Mutex;

/// The view.
pub(crate) const MODE: &str = "remote";
/// The choices for one row: `remote-menu:ROWKEY`.
pub(crate) const MENU: &str = "remote-menu:";
pub(crate) const SAVED: &str = "remote:saved:";
pub(crate) const PEER: &str = "remote:peer:";
pub(crate) const ADD: &str = "remote:add";
pub(crate) const REFRESH: &str = "remote:refresh";
pub(crate) const MISSING: &str = "remote:missing";
pub(crate) const PROBLEM: &str = "remote:problem";
/// Menu rows: `remote:do:ACTION\tROWKEY`.
pub(crate) const DO: &str = "remote:do:";

/// The program the view drives.
pub(crate) const PROGRAM: &str = "niruremote";
/// Cached reads must answer quickly; a refresh probes the tailnet over SSH.
const READ_BUDGET: Duration = Duration::from_millis(2500);
const REFRESH_BUDGET: Duration = Duration::from_secs(20);
const CHANGE_BUDGET: Duration = Duration::from_secs(10);

/// One machine of `niruremote peers --json`.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Peer {
    pub(crate) name: String,
    pub(crate) host: String,
    pub(crate) os: String,
    pub(crate) online: bool,
    pub(crate) state: String,
    /// What NIRUREMOTE says about the state, when it says more.
    pub(crate) detail: String,
    /// Unix seconds.
    pub(crate) last_seen: Option<i64>,
    pub(crate) kinds: Vec<String>,
    /// Monitors of the host's screen, when NIRUREMOTE reports them.
    pub(crate) monitors: u32,
}

/// One saved connection of `niruremote connections --json`.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Conn {
    #[serde(default)]
    pub(crate) id: String,
    #[serde(default)]
    pub(crate) name: String,
    #[serde(default)]
    pub(crate) group: String,
    #[serde(default)]
    pub(crate) target: String,
    #[serde(default)]
    pub(crate) protocol: String,
    #[serde(default)]
    pub(crate) kind: String,
    #[serde(default)]
    pub(crate) options: serde_json::Value,
}

impl Conn {
    fn protocol(&self) -> &str {
        if self.protocol.is_empty() {
            "nirux"
        } else {
            &self.protocol
        }
    }

    fn kind(&self) -> &str {
        if self.kind.is_empty() {
            "screen"
        } else {
            &self.kind
        }
    }

    fn option(&self, key: &str) -> String {
        match self.options.get(key) {
            Some(serde_json::Value::String(s)) => s.clone(),
            Some(serde_json::Value::Number(n)) => n.to_string(),
            _ => String::new(),
        }
    }
}

/// What the view knows: the last answers of NIRUREMOTE.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Model {
    #[serde(default)]
    pub(crate) connections: Vec<Conn>,
    #[serde(default)]
    pub(crate) peers: Vec<Peer>,
    /// Why the lists could not be read, when they could not.
    #[serde(default)]
    pub(crate) problem: String,
    /// Unix seconds of the last tailnet probe.
    #[serde(default)]
    pub(crate) checked: Option<i64>,
}

static MODEL: Mutex<Option<Model>> = Mutex::new(None);
/// A notice from the last change (saved, removed, an error) for the footer.
static NOTE: Mutex<String> = Mutex::new(String::new());

fn model() -> Model {
    MODEL
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .clone()
        .unwrap_or_default()
}

fn set_model(m: Model) {
    *MODEL.lock().unwrap_or_else(|p| p.into_inner()) = Some(m);
}

fn set_note(text: String) {
    *NOTE.lock().unwrap_or_else(|p| p.into_inner()) = text;
}

pub(crate) fn take_note() -> String {
    std::mem::take(&mut *NOTE.lock().unwrap_or_else(|p| p.into_inner()))
}

// ---------------------------------------------------------------------------
// Parsing.

fn text(value: &serde_json::Value, keys: &[&str]) -> String {
    keys.iter()
        .filter_map(|k| value.get(*k))
        .find_map(|v| v.as_str().map(str::trim).filter(|s| !s.is_empty()))
        .unwrap_or_default()
        .to_string()
}

fn number(value: &serde_json::Value, keys: &[&str]) -> Option<i64> {
    keys.iter().filter_map(|k| value.get(*k)).find_map(|v| {
        v.as_i64()
            .or_else(|| v.as_f64().map(|f| f as i64))
            .filter(|n| *n > 0)
    })
}

/// Parse `peers --json`: the 0.3 array, or 0.2's `{"peers":[…]}` with the
/// state under `remote`. The local machine is left out.
pub(crate) fn parse_peers(input: &str) -> Option<Vec<Peer>> {
    let value: serde_json::Value = serde_json::from_str(input.trim()).ok()?;
    let list = match &value {
        serde_json::Value::Array(list) => list,
        serde_json::Value::Object(map) => map.get("peers")?.as_array()?,
        _ => return None,
    };
    let mut peers = Vec::new();
    for entry in list {
        if entry.get("is_self").and_then(|v| v.as_bool()) == Some(true) {
            continue;
        }
        let remote = entry.get("remote").cloned().unwrap_or_default();
        let host = text(entry, &["host", "dns_name", "ip", "name"]);
        let host = host.trim_end_matches('.').to_string();
        if host.is_empty() {
            continue;
        }
        let name = {
            let named = text(entry, &["name"]);
            if named.is_empty() {
                host.split('.').next().unwrap_or(&host).to_string()
            } else {
                named
            }
        };
        let online = entry
            .get("online")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let mut state = text(entry, &["state"]);
        if state.is_empty() {
            state = text(&remote, &["state"]);
        }
        if state.is_empty() || !online {
            // Never more than NIRUREMOTE said: an offline machine is offline.
            state = if online {
                "unknown".into()
            } else {
                "offline".into()
            };
        }
        let detail = {
            let d = text(entry, &["detail"]);
            if d.is_empty() {
                text(&remote, &["detail"])
            } else {
                d
            }
        };
        let kinds: Vec<String> = entry
            .get("kinds")
            .and_then(|v| v.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|k| k.as_str())
                    .filter(|k| matches!(*k, "screen" | "desktop" | "rdp" | "vnc" | "ssh"))
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_else(|| match state.as_str() {
                // NIRUREMOTE 0.2 offers the screen of a ready machine only.
                "ready" | "locked" => vec!["screen".into()],
                "rdp" | "client-ready" => vec!["rdp".into()],
                "vnc" => vec!["vnc".into()],
                _ => Vec::new(),
            });
        peers.push(Peer {
            name,
            host,
            os: text(entry, &["os"]),
            online,
            state,
            detail,
            last_seen: number(entry, &["last_seen", "last_seen_epoch"]),
            kinds,
            monitors: number(entry, &["monitors"]).unwrap_or(0).clamp(0, 16) as u32,
        });
    }
    Some(peers)
}

/// Parse `connections --json`: an array, or `{"connections":[…]}`.
pub(crate) fn parse_connections(input: &str) -> Option<Vec<Conn>> {
    let value: serde_json::Value = serde_json::from_str(input.trim()).ok()?;
    let list = match value {
        serde_json::Value::Array(list) => list,
        serde_json::Value::Object(mut map) => match map.remove("connections")? {
            serde_json::Value::Array(list) => list,
            _ => return None,
        },
        _ => return None,
    };
    Some(
        list.into_iter()
            .filter_map(|v| serde_json::from_value::<Conn>(v).ok())
            .filter(|c| !c.id.is_empty() && !c.target.is_empty())
            .map(|mut c| {
                if c.name.is_empty() {
                    c.name = c.target.clone();
                }
                c
            })
            .collect(),
    )
}

// ---------------------------------------------------------------------------
// Rows.

/// The word a state is shown as, and its rank (ready machines first).
pub(crate) fn badge(state: &str) -> (&'static str, u8) {
    match state {
        "ready" | "client-ready" => ("ready", 0),
        "locked" => ("locked", 1),
        "rdp" => ("RDP", 1),
        "vnc" => ("VNC", 1),
        "no-session" => ("no session", 2),
        "starting" => ("starting", 2),
        "update-needed" => ("update needed", 3),
        "not-installed" => ("not installed", 3),
        "ssh-denied" => ("SSH denied", 3),
        "unsupported-wayland" => ("Wayland, unsupported", 3),
        "unsupported" => ("unsupported", 3),
        "offline" => ("offline", 4),
        "unknown" => ("not checked", 3),
        _ => ("unknown", 3),
    }
}

fn kind_word(kind: &str) -> &'static str {
    match kind {
        "screen" => "my screen",
        "desktop" => "own desktop",
        "rdp" => "RDP",
        "vnc" => "VNC",
        "ssh" => "SSH",
        _ => "",
    }
}

/// `3 min`, `2 h`, `5 days`.
pub(crate) fn ago(now: i64, then: i64) -> String {
    let s = (now - then).max(0);
    if s < 90 {
        "just now".into()
    } else if s < 3600 {
        format!("{} min ago", (s + 30) / 60)
    } else if s < 36 * 3600 {
        format!("{} h ago", (s + 1800) / 3600)
    } else {
        format!("{} days ago", (s + 43200) / 86400)
    }
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// The peer a saved connection points at, if the tailnet has it.
fn peer_for<'a>(conn: &Conn, peers: &'a [Peer]) -> Option<&'a Peer> {
    let target = conn
        .target
        .rsplit('@')
        .next()
        .unwrap_or(&conn.target)
        .trim_end_matches('.');
    let short = target.split('.').next().unwrap_or(target);
    peers.iter().find(|p| {
        p.host.eq_ignore_ascii_case(target)
            || p.name.eq_ignore_ascii_case(target)
            || (!short.is_empty() && p.name.eq_ignore_ascii_case(short))
    })
}

fn peer_detail(p: &Peer, now: i64) -> String {
    let (word, _) = badge(&p.state);
    let mut parts = vec![word.to_string()];
    if !p.os.is_empty() {
        parts.push(p.os.clone());
    }
    let kinds: Vec<&str> = p
        .kinds
        .iter()
        .map(|k| kind_word(k))
        .filter(|k| !k.is_empty())
        .collect();
    if !kinds.is_empty() && p.online {
        parts.push(kinds.join(", "));
    }
    if !p.online {
        if let Some(seen) = p.last_seen {
            parts.push(format!("seen {}", ago(now, seen)));
        }
    } else if !p.detail.is_empty() && p.state != "ready" {
        parts.push(p.detail.chars().take(60).collect());
    }
    parts.join(" · ")
}

fn conn_detail(c: &Conn, peers: &[Peer]) -> String {
    let what = match c.protocol() {
        "nirux" => kind_word(c.kind()).to_string(),
        other => other.to_ascii_uppercase(),
    };
    let mut parts = vec![c.target.clone(), what];
    if c.protocol() == "nirux" || c.protocol() == "ssh" {
        if let Some(p) = peer_for(c, peers) {
            parts.push(badge(&p.state).0.to_string());
        }
    }
    parts.join(" · ")
}

fn info(key: &str, group: &str, name: String, detail: String) -> Item {
    Item {
        key: key.into(),
        group: group.into(),
        name,
        detail,
        keywords: "remote niruremote desktop".into(),
        favorite: false,
        target: Target::Info,
    }
}

fn saved_group(c: &Conn) -> String {
    if c.group.trim().is_empty() {
        "Saved".into()
    } else {
        format!("Saved · {}", c.group.trim())
    }
}

/// The rows of the view for `m`, at `now`.
pub(crate) fn items_from(m: &Model, now: i64) -> Vec<Item> {
    let mut items = Vec::new();
    let mut conns: Vec<&Conn> = m.connections.iter().collect();
    // Ungrouped first, then the groups in name order, names in order.
    conns.sort_by_key(|c| {
        (
            !c.group.trim().is_empty(),
            c.group.trim().to_lowercase(),
            c.name.to_lowercase(),
        )
    });
    for c in conns {
        items.push(Item {
            key: format!("{SAVED}{}", c.id),
            group: saved_group(c),
            name: c.name.clone(),
            detail: conn_detail(c, &m.peers),
            keywords: format!(
                "remote saved connection {} {} {} {}",
                c.group,
                c.target,
                c.protocol(),
                c.kind()
            ),
            favorite: false,
            target: Target::Info,
        });
    }
    let mut peers: Vec<&Peer> = m.peers.iter().collect();
    peers.sort_by_key(|p| (badge(&p.state).1, p.name.to_lowercase()));
    for p in peers {
        items.push(Item {
            key: format!("{PEER}{}", p.host),
            group: "Tailnet".into(),
            name: p.name.clone(),
            detail: peer_detail(p, now),
            keywords: format!(
                "remote tailnet tailscale {} {} {} {}",
                p.host,
                p.os,
                p.state,
                p.kinds.join(" ")
            ),
            favorite: false,
            target: Target::Info,
        });
    }
    if !m.problem.is_empty() {
        items.push(info(
            PROBLEM,
            "Remote",
            "NIRUREMOTE did not answer".into(),
            m.problem.clone(),
        ));
    } else if m.peers.is_empty() && m.connections.is_empty() {
        items.push(info(
            PROBLEM,
            "Remote",
            "No machines yet".into(),
            "Add a connection, or bring a tailnet machine online".into(),
        ));
    }
    items.push(Item {
        key: ADD.into(),
        group: "Remote".into(),
        name: "Add connection…".into(),
        detail: "A NIRUX machine, RDP, VNC or SSH; a password goes to the login keyring".into(),
        keywords: "remote add new saved connection rdp vnc ssh".into(),
        favorite: false,
        target: Target::Info,
    });
    let checked = m
        .checked
        .map(|t| format!("checked {}", ago(now, t)))
        .unwrap_or_else(|| "not checked yet".into());
    items.push(Item {
        key: REFRESH.into(),
        group: "Remote".into(),
        name: "Check the machines again".into(),
        detail: format!("Ctrl+R · {checked}"),
        keywords: "remote refresh check probe again".into(),
        favorite: false,
        target: Target::Info,
    });
    items
}

/// Without NIRUREMOTE the view says how to get it.
pub(crate) fn missing_items() -> Vec<Item> {
    vec![info(
        MISSING,
        "Remote",
        "NIRUREMOTE is not installed".into(),
        "Install it with: nirux extras install niruremote".into(),
    )]
}

// ---------------------------------------------------------------------------
// The cache and the reads.

fn cache_path() -> std::path::PathBuf {
    std::env::var_os("XDG_CACHE_HOME")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".cache")
        })
        .join("nirulauncher/remote.json")
}

fn load_cache() -> Option<Model> {
    let text = std::fs::read_to_string(cache_path()).ok()?;
    serde_json::from_str(&text).ok()
}

/// The cache holds names and states only, never a secret; owner-only all the
/// same, like the rest of the launcher's cache.
fn save_cache(m: &Model) {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let path = cache_path();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let Ok(text) = serde_json::to_string(m) else {
        return;
    };
    let tmp = path.with_extension("json.tmp");
    let written = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&tmp)
        .and_then(|mut f| f.write_all(text.as_bytes()));
    if written.is_ok() {
        let _ = std::fs::rename(&tmp, &path);
    } else {
        let _ = std::fs::remove_file(&tmp);
    }
}

fn first_line(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    text.lines()
        .next()
        .unwrap_or("")
        .trim()
        .trim_start_matches("niruremote: ")
        .chars()
        .take(160)
        .collect()
}

/// Run a read with a time limit. `Err` is the reason, for the view.
fn read(args: &[&str], budget: Duration) -> std::result::Result<String, String> {
    match providers::bounded(PROGRAM, args, budget) {
        Some(out) if out.status.success() => Ok(String::from_utf8_lossy(&out.stdout).into_owned()),
        Some(out) => {
            let line = first_line(&out.stderr);
            Err(if line.is_empty() {
                format!("niruremote {} failed", args.join(" "))
            } else {
                line
            })
        }
        None => Err(format!("niruremote {} did not answer", args.join(" "))),
    }
}

/// Read both lists; `refresh` probes the tailnet first.
pub(crate) fn load(refresh: bool) -> Model {
    providers::forget();
    let previous = model();
    let mut m = Model {
        checked: previous.checked,
        ..Model::default()
    };
    let mut problems = Vec::new();
    match read(&["connections", "--json"], READ_BUDGET) {
        Ok(text) => match parse_connections(&text) {
            Some(list) => m.connections = list,
            None => problems.push("the saved connections are not readable".to_string()),
        },
        Err(e) => problems.push(e),
    }
    let args: &[&str] = if refresh {
        &["peers", "--refresh", "--json"]
    } else {
        &["peers", "--json"]
    };
    match read(args, if refresh { REFRESH_BUDGET } else { READ_BUDGET }) {
        Ok(text) => match parse_peers(&text) {
            Some(list) => {
                m.peers = list;
                if refresh {
                    m.checked = Some(now());
                }
            }
            None => problems.push("the machine list is not readable".to_string()),
        },
        Err(e) => {
            // Keep the machines of the last good answer; say what failed.
            m.peers = previous.peers;
            problems.push(e);
        }
    }
    m.problem = problems.join("; ");
    set_model(m.clone());
    if m.problem.is_empty() {
        save_cache(&m);
    }
    m
}

/// The rows painted at once: the cache of the last open.
pub(crate) fn cached_items() -> Vec<Item> {
    if !in_path(PROGRAM) {
        return missing_items();
    }
    let m = load_cache().unwrap_or_default();
    set_model(m.clone());
    let mut items = items_from(&m, now());
    // The fixed rows come with the real ones; the "no machines" row would be
    // wrong while they load.
    items.retain(|i| i.key != PROBLEM && i.key != ADD && i.key != REFRESH);
    items
}

/// The worker of the first load (NIRUREMOTE's own cache).
pub(crate) fn provider_items() -> Vec<Item> {
    if !in_path(PROGRAM) {
        return missing_items();
    }
    items_from(&load(false), now())
}

/// The worker of a tailnet check.
pub(crate) fn refreshed_items() -> Vec<Item> {
    if !in_path(PROGRAM) {
        return missing_items();
    }
    items_from(&load(true), now())
}

// ---------------------------------------------------------------------------
// Connecting and the choices of a row.

/// What a row offers, in menu order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Choice {
    /// `connect TARGET --kind KIND [--monitor M] [--protocol nirux]`.
    Connect {
        kind: String,
        monitor: Option<String>,
    },
    /// `connect TARGET --protocol rdp|vnc|ssh`.
    Protocol(String),
    Edit,
    Remove,
    Save,
    Copy,
}

/// The `niruremote` argv of a connect.
pub(crate) fn connect_argv(
    target: &str,
    protocol: &str,
    kind: &str,
    monitor: Option<&str>,
) -> Vec<String> {
    let mut argv = vec![PROGRAM.to_string(), "connect".into(), target.to_string()];
    match protocol {
        "" | "nirux" => {
            argv.extend(["--kind".into(), kind.to_string()]);
            if let Some(m) = monitor {
                argv.extend(["--monitor".into(), m.to_string()]);
            }
        }
        other => argv.extend(["--protocol".into(), other.to_string()]),
    }
    argv
}

/// The connect a row's Enter does, or `None` when it has nothing to connect
/// to now (Enter then opens its choices, which say why).
pub(crate) fn default_connect(key: &str, m: &Model) -> Option<Vec<String>> {
    if let Some(id) = key.strip_prefix(SAVED) {
        let c = m.connections.iter().find(|c| c.id == id)?;
        let monitor = c.option("monitor");
        let monitor = (!monitor.is_empty()).then_some(monitor.as_str());
        // By id: NIRUREMOTE applies the saved user, port, options and the
        // password in the keyring; the flags say what this row shows.
        return Some(connect_argv(&c.id, c.protocol(), c.kind(), monitor));
    }
    let host = key.strip_prefix(PEER)?;
    let p = m.peers.iter().find(|p| p.host == host)?;
    if !p.online {
        return None;
    }
    let has = |k: &str| p.kinds.iter().any(|x| x == k);
    match p.state.as_str() {
        "ready" | "locked" if has("screen") => Some(connect_argv(&p.host, "nirux", "screen", None)),
        "ready" | "no-session" if has("desktop") => {
            Some(connect_argv(&p.host, "nirux", "desktop", None))
        }
        "rdp" | "client-ready" if has("rdp") => Some(connect_argv(&p.host, "rdp", "", None)),
        "vnc" if has("vnc") => Some(connect_argv(&p.host, "vnc", "", None)),
        _ => None,
    }
}

/// The choices of a row.
pub(crate) fn choices(key: &str, m: &Model) -> Vec<(Choice, String, String)> {
    let mut out = Vec::new();
    let screen_rows = |out: &mut Vec<(Choice, String, String)>, monitors: u32, note: &str| {
        out.push((
            Choice::Connect {
                kind: "screen".into(),
                monitor: None,
            },
            "Connect: my screen".into(),
            format!("The desktop as it is on that machine{note}"),
        ));
        if monitors > 1 {
            for n in 1..=monitors {
                out.push((
                    Choice::Connect {
                        kind: "screen".into(),
                        // NIRUREMOTE counts --monitor from 0; the label from 1.
                        monitor: Some((n - 1).to_string()),
                    },
                    format!("Connect: my screen, monitor {n}"),
                    "Only this monitor".into(),
                ));
            }
            out.push((
                Choice::Connect {
                    kind: "screen".into(),
                    monitor: Some("all".into()),
                },
                "Connect: my screen, all monitors".into(),
                "Every monitor in one window".into(),
            ));
        }
    };
    let desktop_row = |out: &mut Vec<(Choice, String, String)>| {
        out.push((
            Choice::Connect {
                kind: "desktop".into(),
                monitor: None,
            },
            "Connect: own desktop".into(),
            "A separate desktop in this window's size; it keeps running when you leave".into(),
        ))
    };
    let protocol_row = |out: &mut Vec<(Choice, String, String)>, p: &str| {
        let (name, detail) = match p {
            "rdp" => (
                "Connect over RDP",
                "Windows or a GNOME/KDE desktop's own RDP",
            ),
            "vnc" => (
                "Connect over VNC",
                "macOS screen sharing or another VNC server",
            ),
            _ => ("Open SSH", "A terminal on that machine"),
        };
        out.push((Choice::Protocol(p.into()), name.into(), detail.into()));
    };
    if let Some(id) = key.strip_prefix(SAVED) {
        let Some(c) = m.connections.iter().find(|c| c.id == id) else {
            return out;
        };
        match c.protocol() {
            "nirux" => {
                let monitors = peer_for(c, &m.peers).map_or(0, |p| p.monitors);
                screen_rows(&mut out, monitors, "");
                desktop_row(&mut out);
            }
            p => protocol_row(&mut out, p),
        }
        out.push((
            Choice::Edit,
            "Edit…".into(),
            "Name, group, target, kind and password".into(),
        ));
        out.push((
            Choice::Remove,
            "Remove".into(),
            "Forget this connection and its saved password".into(),
        ));
        out.push((Choice::Copy, "Copy the address".into(), c.target.clone()));
        return out;
    }
    let Some(p) = key
        .strip_prefix(PEER)
        .and_then(|h| m.peers.iter().find(|p| p.host == h))
    else {
        return out;
    };
    if p.online {
        let has = |k: &str| p.kinds.iter().any(|x| x == k);
        if has("screen") {
            let note = if p.state == "locked" {
                " (locked: you see its lock screen)"
            } else {
                ""
            };
            screen_rows(&mut out, p.monitors, note);
        }
        if has("desktop") {
            desktop_row(&mut out);
        }
        for proto in ["rdp", "vnc", "ssh"] {
            if has(proto) {
                protocol_row(&mut out, proto);
            }
        }
    }
    out.push((
        Choice::Save,
        "Save as a connection…".into(),
        "Keep it in a group with its kind".into(),
    ));
    out.push((Choice::Copy, "Copy the address".into(), p.host.clone()));
    out
}

fn choice_code(choice: &Choice) -> String {
    match choice {
        Choice::Connect { kind, monitor } => {
            format!("connect/{kind}/{}", monitor.as_deref().unwrap_or(""))
        }
        Choice::Protocol(p) => format!("protocol/{p}"),
        Choice::Edit => "edit".into(),
        Choice::Remove => "remove".into(),
        Choice::Save => "save".into(),
        Choice::Copy => "copy".into(),
    }
}

fn parse_choice(code: &str) -> Option<Choice> {
    let mut parts = code.split('/');
    Some(match parts.next()? {
        "connect" => Choice::Connect {
            kind: parts.next()?.to_string(),
            monitor: parts.next().filter(|m| !m.is_empty()).map(str::to_string),
        },
        "protocol" => Choice::Protocol(parts.next()?.to_string()),
        "edit" => Choice::Edit,
        "remove" => Choice::Remove,
        "save" => Choice::Save,
        "copy" => Choice::Copy,
        _ => return None,
    })
}

/// The heading row of a menu: what the row is and its state.
fn menu_heading(key: &str, m: &Model) -> Item {
    let (name, detail) = if let Some(id) = key.strip_prefix(SAVED) {
        match m.connections.iter().find(|c| c.id == id) {
            Some(c) => (c.name.clone(), conn_detail(c, &m.peers)),
            None => ("This connection is gone".into(), String::new()),
        }
    } else if let Some(p) = key
        .strip_prefix(PEER)
        .and_then(|h| m.peers.iter().find(|p| p.host == h))
    {
        let mut detail = peer_detail(p, now());
        if !p.detail.is_empty() && p.state == "ready" {
            detail.push_str(&format!(" · {}", p.detail));
        }
        (p.name.clone(), detail)
    } else {
        ("This machine is gone".into(), String::new())
    };
    info(&format!("{}remote:{key}", keys::HEADING), "", name, detail)
}

/// The rows of `remote-menu:ROWKEY`.
pub(crate) fn menu_items(row: &str) -> Vec<Item> {
    let m = model();
    let mut items = vec![menu_heading(row, &m)];
    for (choice, name, detail) in choices(row, &m) {
        items.push(Item {
            key: format!("{DO}{}\t{row}", choice_code(&choice)),
            group: String::new(),
            name,
            detail,
            keywords: "remote connect".into(),
            favorite: false,
            target: Target::Info,
        });
    }
    items
}

// ---------------------------------------------------------------------------
// Add, edit and remove.

/// The fields of the form, in order.
pub(crate) const FIELDS: [&str; 7] = [
    "Name", "Group", "Target", "Protocol", "Kind", "User", "Password",
];
pub(crate) const PROTOCOLS: [&str; 4] = ["nirux", "rdp", "vnc", "ssh"];
pub(crate) const KINDS: [&str; 2] = ["screen", "desktop"];

/// The add/edit form in the query line. The password lives here only until
/// it is handed to NIRUREMOTE. No `Debug`: it would print the password.
#[derive(Clone, Default)]
pub(crate) struct Form {
    /// The connection edited, or `None` for a new one.
    pub(crate) id: Option<String>,
    pub(crate) stage: usize,
    pub(crate) values: [String; 7],
    pub(crate) buffer: String,
}

impl Form {
    pub(crate) fn new_from(conn: Option<&Conn>, peer: Option<&Peer>) -> Self {
        let mut f = Form::default();
        if let Some(c) = conn {
            f.id = Some(c.id.clone());
            f.values = [
                c.name.clone(),
                c.group.clone(),
                c.target.clone(),
                c.protocol().to_string(),
                c.kind().to_string(),
                c.option("user"),
                String::new(),
            ];
        } else if let Some(p) = peer {
            f.values[0] = p.name.clone();
            f.values[2] = p.host.clone();
            let has = |k: &str| p.kinds.iter().any(|x| x == k);
            f.values[3] = if has("screen") || has("desktop") || p.kinds.is_empty() {
                "nirux"
            } else {
                p.kinds[0].as_str()
            }
            .to_string();
            f.values[4] = if !has("screen") && has("desktop") {
                "desktop".into()
            } else {
                "screen".into()
            };
        } else {
            f.values[3] = "nirux".into();
            f.values[4] = "screen".into();
        }
        f.buffer = f.values[0].clone();
        f
    }

    fn protocol(&self) -> &str {
        &self.values[3]
    }

    /// Whether a stage is asked for the chosen protocol.
    pub(crate) fn asks(&self, stage: usize) -> bool {
        match stage {
            4 => self.protocol() == "nirux",
            5 => matches!(self.protocol(), "rdp" | "ssh"),
            6 => matches!(self.protocol(), "rdp" | "vnc"),
            _ => stage < FIELDS.len(),
        }
    }

    pub(crate) fn is_secret(&self) -> bool {
        self.stage == 6
    }

    /// The query line: `Name: othala`, `Password (Enter keeps it): ****`.
    pub(crate) fn prompt(&self) -> String {
        let label = FIELDS[self.stage];
        let shown = if self.is_secret() {
            "*".repeat(self.buffer.chars().count())
        } else {
            self.buffer.clone()
        };
        let hint = match self.stage {
            1 => " (optional)",
            3 => " (Tab: nirux, rdp, vnc, ssh)",
            4 => " (Tab: screen, desktop)",
            5 => " (optional)",
            6 if self.id.is_some() => " (empty keeps the saved one)",
            6 => " (optional, kept in the login keyring)",
            _ => "",
        };
        format!("{label}{hint}: {shown}")
    }

    /// Tab on a choice field: the next value.
    pub(crate) fn cycle(&mut self) {
        let list: &[&str] = match self.stage {
            3 => &PROTOCOLS,
            4 => &KINDS,
            _ => return,
        };
        let at = list.iter().position(|v| *v == self.buffer.trim());
        self.buffer = list[at.map_or(0, |i| (i + 1) % list.len())].to_string();
    }

    /// Enter: check the field and go on. `Ok(true)` when the form is done.
    pub(crate) fn next(&mut self) -> std::result::Result<bool, String> {
        let value = if self.is_secret() {
            self.buffer.clone()
        } else {
            self.buffer.trim().to_string()
        };
        check_field(self.stage, &value)?;
        self.values[self.stage] = value;
        self.stage += 1;
        while self.stage < FIELDS.len() && !self.asks(self.stage) {
            self.stage += 1;
        }
        if self.stage >= FIELDS.len() {
            self.buffer.clear();
            return Ok(true);
        }
        self.buffer = if self.is_secret() {
            String::new()
        } else {
            self.values[self.stage].clone()
        };
        Ok(false)
    }

    /// The `niruremote` arguments (the password goes on standard input).
    pub(crate) fn argv(&self) -> Vec<String> {
        let mut argv = vec!["connections".to_string()];
        match &self.id {
            Some(id) => argv.extend(["edit".into(), id.clone()]),
            None => argv.push("add".into()),
        }
        let v = &self.values;
        argv.extend([
            "--name".into(),
            v[0].clone(),
            "--group".into(),
            v[1].clone(),
            "--target".into(),
            v[2].clone(),
            "--protocol".into(),
            v[3].clone(),
        ]);
        if self.asks(4) {
            argv.extend(["--kind".into(), v[4].clone()]);
        }
        if self.asks(5) && !v[5].is_empty() {
            argv.extend(["--option".into(), format!("user={}", v[5])]);
        }
        if self.asks(6) && !v[6].is_empty() {
            argv.push("--password-stdin".into());
        }
        argv
    }

    pub(crate) fn password(&self) -> Option<&str> {
        (self.asks(6) && !self.values[6].is_empty()).then_some(self.values[6].as_str())
    }
}

/// The rules of each field. Targets are a host, `user@host` or an address
/// with a port; nothing that could read as an option or a shell word.
pub(crate) fn check_field(stage: usize, value: &str) -> std::result::Result<(), String> {
    let printable = |v: &str| !v.chars().any(char::is_control);
    match stage {
        0 if value.is_empty() => Err("A connection needs a name".into()),
        0 | 1 if value.chars().count() > 64 || !printable(value) => {
            Err("Use at most 64 printable characters".into())
        }
        2 if value.is_empty() => {
            Err("Type the machine: a host name, user@host or an address".into())
        }
        2 if value.starts_with('-')
            || value.len() > 253
            || !value
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "._-:@[]".contains(c)) =>
        {
            Err(
                "A target is a host name, user@host or an address (letters, digits, . - : @)"
                    .into(),
            )
        }
        3 if !PROTOCOLS.contains(&value) => Err("Protocol: nirux, rdp, vnc or ssh (Tab)".into()),
        4 if !KINDS.contains(&value) => Err("Kind: screen or desktop (Tab)".into()),
        5 if value.len() > 64
            || value.starts_with('-')
            || !value
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "._-\\@".contains(c)) =>
        {
            Err("A user name has letters, digits and . _ - \\ @".into())
        }
        6 if value.len() > 1024 || !printable(value) => Err("That password cannot be used".into()),
        _ => Ok(()),
    }
}

/// Run `niruremote ARGS`, with `input` on standard input. The answer's first
/// line on failure.
fn change(args: &[String], input: Option<&str>) -> std::result::Result<(), String> {
    use std::io::Write;
    let mut child = Command::new(PROGRAM)
        .args(args)
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("cannot start niruremote: {e}"))?;
    if let (Some(text), Some(mut stdin)) = (input, child.stdin.take()) {
        let _ = stdin.write_all(text.as_bytes());
        let _ = stdin.write_all(b"\n");
    }
    let deadline = Instant::now() + CHANGE_BUDGET;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let mut err = Vec::new();
                if let Some(mut stderr) = child.stderr.take() {
                    let _ = stderr.read_to_end(&mut err);
                }
                return if status.success() {
                    Ok(())
                } else {
                    let line = first_line(&err);
                    Err(if line.is_empty() {
                        "niruremote refused the change".into()
                    } else {
                        line
                    })
                };
            }
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(20)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("niruremote did not answer".into());
            }
        }
    }
}

/// The view's own state in the window.
#[derive(Default)]
pub(crate) struct State {
    /// The background tailnet check has been started for this open.
    pub(crate) refreshing: bool,
    pub(crate) checking: bool,
    pub(crate) form: Option<Form>,
    /// The row whose Remove waits for a second Enter.
    pub(crate) remove: Option<String>,
}

/// The NIRU Actions row that opens the view.
pub(crate) fn action_item() -> Item {
    Item {
        key: "action:remote".into(),
        group: "NIRU Actions".into(),
        name: "Remote".into(),
        detail: "Connect to another machine: saved connections and the tailnet".into(),
        keywords: "remote desktop niruremote connect rdp vnc ssh screen tailnet fjärr".into(),
        favorite: false,
        target: Target::Mode(MODE.into()),
    }
}

/// The Tailscale view's row that opens the view, when NIRUREMOTE is there.
pub(crate) fn tailscale_item() -> Option<Item> {
    in_path(PROGRAM).then(|| Item {
        key: "tailscale:remote".into(),
        group: "Tailscale".into(),
        name: "Remote desktop…".into(),
        detail: "NIRUREMOTE: connect to a machine's screen or an own desktop".into(),
        keywords: "tailscale remote desktop niruremote".into(),
        favorite: false,
        target: Target::Mode(MODE.into()),
    })
}

impl Ui {
    pub(crate) fn in_remote(&self) -> bool {
        self.mode == MODE || self.mode.starts_with(MENU)
    }

    /// Load the rows again in a worker, after `job` (a change) if given.
    fn remote_reload(
        &mut self,
        job: Option<Box<dyn FnOnce() -> std::result::Result<String, String> + Send>>,
        refresh: bool,
    ) -> Result<()> {
        if self.mode != MODE {
            self.switch_mode(MODE)?;
        }
        self.remote.checking = refresh;
        self.remote.refreshing = true;
        self.catalog_rx = Some(start_provider_job(Box::new(move || {
            if let Some(job) = job {
                match job() {
                    Ok(note) => set_note(note),
                    Err(e) => set_note(e),
                }
            }
            if refresh {
                refreshed_items()
            } else {
                provider_items()
            }
        })));
        self.catalog_for = MODE.into();
        self.moved = true;
        self.draw()
    }

    /// Ctrl+R: check the tailnet again.
    pub(crate) fn remote_refresh(&mut self) -> Result<()> {
        if self.mode != MODE || !in_path(PROGRAM) {
            return Ok(());
        }
        self.remote_reload(None, true)
    }

    /// Called when rows of the view arrived: show a change's notice, and
    /// start the tailnet check once per open.
    pub(crate) fn remote_arrived(&mut self) {
        let note = take_note();
        if !note.is_empty() {
            self.error = note;
        }
        self.remote.checking = false;
        if self.mode == MODE && !self.remote.refreshing && in_path(PROGRAM) {
            self.remote.refreshing = true;
            self.remote.checking = true;
            self.catalog_rx = Some(start_provider_job(Box::new(refreshed_items)));
            self.catalog_for = MODE.into();
        }
    }

    /// Right, Ctrl+Enter or Shift+Enter: the choices of the selected row.
    pub(crate) fn remote_menu(&mut self) -> Result<bool> {
        let Some(&index) = self.filtered.get(self.selected) else {
            return Ok(false);
        };
        let key = self.items[index].key.clone();
        if !(key.starts_with(SAVED) || key.starts_with(PEER)) {
            return Ok(false);
        }
        self.remote.remove = None;
        self.switch_mode(&format!("{MENU}{key}"))?;
        // The heading is not a choice.
        self.refilter();
        self.draw()?;
        Ok(true)
    }

    fn open_form(&mut self, form: Form) -> Result<Option<bool>> {
        self.remote.form = Some(form);
        self.error.clear();
        self.draw()?;
        Ok(Some(true))
    }

    /// Enter on a row of the view or a menu. `None`: not one of ours.
    pub(crate) fn remote_execute(&mut self, key: &str) -> Result<Option<bool>> {
        if !self.in_remote() {
            return Ok(None);
        }
        let m = model();
        if key == ADD {
            return self.open_form(Form::new_from(None, None));
        }
        if key == REFRESH {
            self.remote_refresh()?;
            return Ok(Some(true));
        }
        if key == MISSING || key == PROBLEM || key.starts_with(keys::HEADING) {
            return Ok(Some(true));
        }
        if key.starts_with(SAVED) || key.starts_with(PEER) {
            let menu = self.enter_ctrl || self.enter_shift;
            if !menu {
                if let Some(argv) = default_connect(key, &m) {
                    return self.remote_spawn(key, argv);
                }
            }
            self.remote_menu()?;
            return Ok(Some(true));
        }
        let Some(rest) = key.strip_prefix(DO) else {
            return Ok(None);
        };
        let Some((code, row)) = rest.split_once('\t') else {
            return Ok(Some(true));
        };
        let Some(choice) = parse_choice(code) else {
            return Ok(Some(true));
        };
        let conn = row
            .strip_prefix(SAVED)
            .and_then(|id| m.connections.iter().find(|c| c.id == id));
        let peer = row
            .strip_prefix(PEER)
            .and_then(|h| m.peers.iter().find(|p| p.host == h));
        let target = conn
            .map(|c| c.target.clone())
            .or_else(|| peer.map(|p| p.host.clone()))
            .unwrap_or_default();
        // A saved connection connects by its id (its options and password).
        let connect_to = conn.map(|c| c.id.clone()).unwrap_or_else(|| target.clone());
        if target.is_empty() {
            self.error = "That machine is no longer listed".into();
            self.draw()?;
            return Ok(Some(true));
        }
        if choice != Choice::Remove {
            self.remote.remove = None;
        }
        match choice {
            Choice::Connect { kind, monitor } => {
                let argv = connect_argv(&connect_to, "nirux", &kind, monitor.as_deref());
                self.remote_spawn(row, argv)
            }
            Choice::Protocol(p) => {
                let argv = connect_argv(&connect_to, &p, "", None);
                self.remote_spawn(row, argv)
            }
            Choice::Copy => match copy_to_clipboard(&target) {
                Ok(()) => Ok(Some(false)),
                Err(e) => {
                    self.error = e;
                    self.draw()?;
                    Ok(Some(true))
                }
            },
            Choice::Edit => self.open_form(Form::new_from(conn, None)),
            Choice::Save => self.open_form(Form::new_from(None, peer)),
            Choice::Remove => {
                let Some(c) = conn else {
                    return Ok(Some(true));
                };
                if self.remote.remove.as_deref() != Some(key) {
                    self.remote.remove = Some(key.to_string());
                    self.error = format!("Press Enter again to remove {}", c.name);
                    self.draw()?;
                    return Ok(Some(true));
                }
                self.remote.remove = None;
                let args = vec!["connections".into(), "remove".into(), c.id.clone()];
                let name = c.name.clone();
                self.remote_reload(
                    Some(Box::new(move || {
                        change(&args, None).map(|()| format!("Removed {name}"))
                    })),
                    false,
                )?;
                Ok(Some(true))
            }
        }
    }

    fn remote_spawn(&mut self, key: &str, argv: Vec<String>) -> Result<Option<bool>> {
        // A target is never an option, whatever a list said.
        if argv
            .get(2)
            .is_none_or(|t| t.is_empty() || t.starts_with('-'))
        {
            self.error = "That target cannot be used".into();
            self.draw()?;
            return Ok(Some(true));
        }
        match spawn_command(&argv, None, false, &self.cfg) {
            Ok(()) => {
                record_usage(key);
                Ok(Some(false))
            }
            Err(e) => {
                self.error = e;
                self.draw()?;
                Ok(Some(true))
            }
        }
    }

    /// Keys while the add/edit form is open.
    pub(crate) fn remote_form_key(&mut self, key: u32) -> Result<()> {
        let Some(mut form) = self.remote.form.take() else {
            return Ok(());
        };
        match key {
            0xff1b => {
                self.error = "Nothing was saved".into();
            }
            0xff09 | 0xfe20 => {
                form.cycle();
                self.remote.form = Some(form);
            }
            0xff0d | 0xff8d => match form.next() {
                Ok(true) => {
                    let args = form.argv();
                    let password = form.password().map(str::to_string);
                    let name = form.values[0].clone();
                    let edited = form.id.is_some();
                    drop(form);
                    self.error.clear();
                    self.remote_reload(
                        Some(Box::new(move || {
                            let done = change(&args, password.as_deref());
                            drop(password);
                            done.map(|()| {
                                if edited {
                                    format!("Saved {name}")
                                } else {
                                    format!("Added {name}")
                                }
                            })
                        })),
                        false,
                    )?;
                    return Ok(());
                }
                Ok(false) => {
                    self.error.clear();
                    self.remote.form = Some(form);
                }
                Err(e) => {
                    self.error = e;
                    self.remote.form = Some(form);
                }
            },
            0xff08 => {
                form.buffer.pop();
                self.remote.form = Some(form);
            }
            _ if is_text_key(key) => {
                if let Some(ch) = key_char(key) {
                    if !ch.is_control() {
                        form.buffer.push(ch);
                    }
                }
                self.remote.form = Some(form);
            }
            _ => self.remote.form = Some(form),
        }
        self.draw()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The 0.3 contract.
    const PEERS: &str = r#"[
      {"name":"othala","host":"othala.tail.ts.net","os":"linux","online":true,"state":"ready","last_seen":1765270000,"kinds":["screen","desktop"],"monitors":2},
      {"name":"void3","host":"void3.tail.ts.net","os":"linux","online":true,"state":"locked","kinds":["screen","desktop"]},
      {"name":"server","host":"server.tail.ts.net","os":"linux","online":true,"state":"no-session","kinds":["desktop","ssh"]},
      {"name":"winhost","host":"winhost.tail.ts.net","os":"windows","online":true,"state":"rdp","kinds":["rdp"]},
      {"name":"oldbox","host":"oldbox.tail.ts.net","os":"linux","online":true,"state":"update-needed","kinds":[]},
      {"name":"laptop","host":"laptop.tail.ts.net","os":"linux","online":false,"state":"offline","last_seen":1765266400,"kinds":["screen"]}
    ]"#;

    const CONNS: &str = r#"[
      {"id":"c2","name":"Studio","group":"Home","target":"othala.tail.ts.net","protocol":"nirux","kind":"desktop","options":{}},
      {"id":"c1","name":"Office PC","group":"Work","target":"user@winhost","protocol":"rdp","kind":"screen","options":{"user":"anna"}},
      {"id":"c3","name":"Mac","group":"","target":"mac.local","protocol":"vnc","kind":"screen","options":{}}
    ]"#;

    fn sample() -> Model {
        Model {
            connections: parse_connections(CONNS).unwrap(),
            peers: parse_peers(PEERS).unwrap(),
            problem: String::new(),
            checked: Some(1765270000),
        }
    }

    #[test]
    fn saved_connections_come_grouped_then_the_tailnet_by_state() {
        let items = items_from(&sample(), 1765270120);
        let rows: Vec<(String, String)> = items
            .iter()
            .map(|i| (i.group.clone(), i.name.clone()))
            .collect();
        assert_eq!(rows[0], ("Saved".into(), "Mac".into()));
        assert_eq!(rows[1], ("Saved · Home".into(), "Studio".into()));
        assert_eq!(rows[2], ("Saved · Work".into(), "Office PC".into()));
        let tailnet: Vec<&str> = items
            .iter()
            .filter(|i| i.group == "Tailnet")
            .map(|i| i.name.as_str())
            .collect();
        assert_eq!(
            tailnet,
            ["othala", "void3", "winhost", "server", "oldbox", "laptop"]
        );
        let detail = |name: &str| {
            items
                .iter()
                .find(|i| i.group == "Tailnet" && i.name == name)
                .unwrap()
                .detail
                .clone()
        };
        assert_eq!(detail("othala"), "ready · linux · my screen, own desktop");
        assert_eq!(detail("void3"), "locked · linux · my screen, own desktop");
        assert_eq!(detail("server"), "no session · linux · own desktop, SSH");
        assert_eq!(detail("laptop"), "offline · linux · seen 1 h ago");
        assert_eq!(items[1].detail, "othala.tail.ts.net · own desktop · ready");
        assert_eq!(items[2].detail, "user@winhost · RDP");
        assert_eq!(items.last().unwrap().key, REFRESH);
        assert_eq!(items.last().unwrap().detail, "Ctrl+R · checked 2 min ago");
    }

    #[test]
    fn enter_connects_only_what_is_there() {
        let m = sample();
        let argv = |key: &str| default_connect(key, &m).map(|a| a.join(" "));
        assert_eq!(
            argv("remote:peer:othala.tail.ts.net").unwrap(),
            "niruremote connect othala.tail.ts.net --kind screen"
        );
        // A locked screen is still a screen: NIRULOCK shows, nothing unlocks.
        assert_eq!(
            argv("remote:peer:void3.tail.ts.net").unwrap(),
            "niruremote connect void3.tail.ts.net --kind screen"
        );
        assert_eq!(
            argv("remote:peer:server.tail.ts.net").unwrap(),
            "niruremote connect server.tail.ts.net --kind desktop"
        );
        assert_eq!(
            argv("remote:peer:winhost.tail.ts.net").unwrap(),
            "niruremote connect winhost.tail.ts.net --protocol rdp"
        );
        assert!(argv("remote:peer:oldbox.tail.ts.net").is_none());
        assert!(argv("remote:peer:laptop.tail.ts.net").is_none());
        assert_eq!(
            argv("remote:saved:c2").unwrap(),
            "niruremote connect c2 --kind desktop"
        );
        assert_eq!(
            argv("remote:saved:c1").unwrap(),
            "niruremote connect c1 --protocol rdp"
        );
    }

    #[test]
    fn the_choices_offer_kinds_monitors_and_management() {
        let m = sample();
        let names = |key: &str| -> Vec<String> {
            choices(key, &m).into_iter().map(|(_, n, _)| n).collect()
        };
        assert_eq!(
            names("remote:peer:othala.tail.ts.net"),
            [
                "Connect: my screen",
                "Connect: my screen, monitor 1",
                "Connect: my screen, monitor 2",
                "Connect: my screen, all monitors",
                "Connect: own desktop",
                "Save as a connection…",
                "Copy the address"
            ]
        );
        let first = choices("remote:peer:othala.tail.ts.net", &m)
            .into_iter()
            .find(|(_, n, _)| n == "Connect: my screen, monitor 1")
            .map(|(c, _, _)| c);
        assert_eq!(
            first,
            Some(Choice::Connect {
                kind: "screen".into(),
                monitor: Some("0".into())
            })
        );
        assert_eq!(
            names("remote:peer:laptop.tail.ts.net"),
            ["Save as a connection…", "Copy the address"]
        );
        assert_eq!(
            names("remote:saved:c1"),
            ["Connect over RDP", "Edit…", "Remove", "Copy the address"]
        );
        for (choice, _, _) in choices("remote:peer:server.tail.ts.net", &m) {
            assert_eq!(parse_choice(&choice_code(&choice)), Some(choice));
        }
    }

    #[test]
    fn older_and_odd_answers_are_read_truthfully() {
        // NIRUREMOTE 0.2: an object with the state under `remote`.
        let old = r#"{"schema":1,"peers":[
          {"host":"desktop.tail.ts.net","dns_name":"desktop.tail.ts.net","ip":"100.64.0.10","os":"linux","online":true,"is_self":false,"remote":{"state":"ready","detail":"X11 :0"}},
          {"host":"me.tail.ts.net","online":true,"is_self":true,"remote":{"state":"ready"}},
          {"dns_name":"gone.tail.ts.net.","online":false,"last_seen_epoch":5,"remote":{"state":"ready"}}
        ]}"#;
        let peers = parse_peers(old).unwrap();
        assert_eq!(peers.len(), 2);
        assert_eq!(peers[0].name, "desktop");
        assert_eq!(peers[0].kinds, ["screen"]);
        // Offline wins over a stale "ready".
        assert_eq!(peers[1].host, "gone.tail.ts.net");
        assert_eq!(peers[1].state, "offline");
        assert_eq!(peers[1].last_seen, Some(5));
        assert!(parse_peers("garbage").is_none());
        assert!(parse_connections("{}").is_none());
        // Rows without an id or target are dropped.
        let c = parse_connections(
            r#"[{"id":"","target":"x"},{"id":"a","target":""},{"id":"b","target":"t"}]"#,
        )
        .unwrap();
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].name, "t");
    }

    #[test]
    fn the_form_asks_what_the_protocol_needs_and_keeps_secrets_off_argv() {
        let mut f = Form::new_from(None, None);
        for (typed, done) in [("Office", false), ("Work", false), ("winhost", false)] {
            f.buffer = typed.into();
            assert_eq!(f.next(), Ok(done));
        }
        // Protocol: Tab cycles.
        assert_eq!(f.stage, 3);
        assert_eq!(f.buffer, "nirux");
        f.cycle();
        assert_eq!(f.buffer, "rdp");
        assert_eq!(f.next(), Ok(false));
        // RDP skips Kind and asks for the user, then the password.
        assert_eq!(f.stage, 5);
        f.buffer = "anna".into();
        assert_eq!(f.next(), Ok(false));
        assert!(f.is_secret());
        f.buffer = "s3cret pass".into();
        assert!(f.prompt().ends_with("***********"));
        assert!(!f.prompt().contains("s3cret"));
        assert_eq!(f.next(), Ok(true));
        let argv = f.argv().join(" ");
        assert_eq!(
            argv,
            "connections add --name Office --group Work --target winhost --protocol rdp --option user=anna --password-stdin"
        );
        assert!(!argv.contains("s3cret"));
        assert_eq!(f.password(), Some("s3cret pass"));

        // A NIRUX machine: no user, no password.
        let m = sample();
        let mut f = Form::new_from(m.connections.iter().find(|c| c.id == "c2"), None);
        while !f.next().unwrap() {}
        assert_eq!(
            f.argv().join(" "),
            "connections edit c2 --name Studio --group Home --target othala.tail.ts.net --protocol nirux --kind desktop"
        );
        assert_eq!(f.password(), None);
    }

    #[test]
    fn fields_refuse_what_could_be_an_option_or_a_shell_word() {
        assert!(check_field(0, "").is_err());
        assert!(check_field(2, "-oProxyCommand=x").is_err());
        assert!(check_field(2, "host;rm").is_err());
        assert!(check_field(2, "a b").is_err());
        assert!(check_field(2, "user@host.tail.ts.net").is_ok());
        assert!(check_field(2, "[fd7a::1]:3389").is_ok());
        assert!(check_field(3, "telnet").is_err());
        assert!(check_field(4, "desktop").is_ok());
        assert!(check_field(5, "-x").is_err());
        assert!(check_field(5, "DOMAIN\\anna").is_ok());
        assert!(check_field(6, "with spaces and ünicode").is_ok());
    }
}

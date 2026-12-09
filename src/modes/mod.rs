//! The views. Each view paints its rows that need no provider at once and
//! loads the rest in a worker ([`view_catalog`]).

use crate::*;

pub(crate) mod actions;
pub(crate) mod apps;
pub(crate) mod audio;
pub(crate) mod bar;
pub(crate) mod clip;
pub(crate) mod colors;
pub(crate) mod demos;
pub(crate) mod emoji;
pub(crate) mod files;
pub(crate) mod health;
pub(crate) mod keys;
pub(crate) mod manual;
pub(crate) mod network;
pub(crate) mod note;
pub(crate) mod remote;
pub(crate) mod screensaver;
pub(crate) mod settings;
pub(crate) mod web;
pub(crate) mod workmodes;

/// Provider rows for a view, built in a worker thread.
pub(crate) type ProviderJob = Box<dyn FnOnce() -> Vec<Item> + Send>;

/// What a view paints at once, plus the provider rows that follow.
pub(crate) struct ViewCatalog {
    pub(crate) items: Vec<Item>,
    pub(crate) job: Option<ProviderJob>,
}

/// A row that stands in for provider rows that are still loading.
pub(crate) fn pending_item(mode: &str) -> Item {
    let (group, name) = match mode {
        "actions" | "system-actions" => ("System", "Loading devices, displays and diagnostics…"),
        "apps" => ("Saved actions", "Loading saved actions…"),
        "health" => (
            "Health",
            "Checking NIRUX, audio, network, display and capture…",
        ),
        "clip" => ("Capture", "Loading capture profiles…"),
        m if m.starts_with(CLIP_INPUTS_MODE) => ("Inputs", "Loading inputs…"),
        "microphone" => ("Audio", "Loading microphones…"),
        "bluetooth" => ("Bluetooth", "Loading Bluetooth…"),
        "bluetooth-pair" => (
            "Pair a device",
            "Searching for Bluetooth devices nearby (10 s): put the device in pairing mode…",
        ),
        "share" => ("NIRU Share", "Loading NIRU Share…"),
        m if m.starts_with(DISCORD_MODE) => ("Discord", "Preparing the preview…"),
        "tailscale" => ("Tailscale", "Loading Tailscale peers…"),
        "displays" => ("Displays", "Loading displays…"),
        "power" => ("Power", "Loading power profiles…"),
        "keys" => ("Shortcuts", "Loading keybindings…"),
        "manual" => ("", "Loading the manual…"),
        "themes" => ("Appearance", "Loading themes…"),
        "timing" => ("Timing", "Loading idle and lock timing…"),
        "input" => ("Input", "Loading input devices…"),
        "bar" => ("Bar", "Loading the bar…"),
        "screensaver" => ("Screensaver", "Loading the screensaver…"),
        "demos" => ("Demos", "Loading the demos…"),
        "modes" => ("Modes", "Loading the modes…"),
        "remote" => ("Remote", "Reading NIRUREMOTE…"),
        _ => ("", "Loading…"),
    };
    Item {
        key: format!("pending:{mode}"),
        group: group.into(),
        name: name.into(),
        detail: "…".into(),
        keywords: String::new(),
        favorite: false,
        target: Target::Info,
    }
}

pub(crate) fn is_pending(item: &Item) -> bool {
    item.key.starts_with("pending:")
}

pub(crate) fn saved_action_rows() -> Vec<Item> {
    let mut items = Vec::new();
    append_saved_actions(&mut items, &load_saved_actions());
    items
}

/// The rows of a view: the ones that need no provider, and a job for the rest.
pub(crate) fn view_catalog(
    mode: &str,
    cfg: &Config,
    c: &RustConnection,
    root: Window,
) -> ViewCatalog {
    let job = |job: ProviderJob, mut items: Vec<Item>| {
        items.push(pending_item(mode));
        ViewCatalog {
            items,
            job: Some(job),
        }
    };
    let ready = |items: Vec<Item>| ViewCatalog { items, job: None };
    match mode {
        "clip" => job(Box::new(clip_provider_items), clip_static_items()),
        m if m.starts_with(CLIP_INPUTS_MODE) => {
            let source = m[CLIP_INPUTS_MODE.len()..].to_string();
            job(Box::new(move || clip_input_items(&source)), Vec::new())
        }
        "actions" => {
            let mut items = action_static_items(cfg);
            items.extend(switch_items(c, root, false));
            items.extend(window_items(c, root));
            items.extend(app_items(desktop::discover()));
            // Every NIRUSETTINGS setting (its schema files, a few ms).
            items.extend(crate::catalog::setting_items());
            job(
                Box::new(|| {
                    let mut items = action_provider_items();
                    items.extend(saved_action_rows());
                    // The commands of the manual's command reference.
                    items.extend(crate::catalog::command_items());
                    items
                }),
                items,
            )
        }
        "system-actions" => {
            let mut items = action_static_items(cfg);
            items.extend(switch_items(c, root, false));
            job(
                Box::new(|| {
                    let mut items = action_provider_items();
                    items.extend(saved_action_rows());
                    items
                }),
                items,
            )
        }
        "microphone" => job(Box::new(microphone_items), Vec::new()),
        "bluetooth" => job(Box::new(bluetooth_items), Vec::new()),
        "bluetooth-pair" => job(Box::new(bluetooth_pair_items), Vec::new()),
        "agent" => ready(agent_items()),
        "note" => job(
            Box::new(note::note_share_items),
            note::note_local_items(cfg),
        ),
        "share" => job(Box::new(share_items), Vec::new()),
        "share-pair" => ready(share_pair_items()),
        m if m.starts_with(DISCORD_MODE) => {
            let name = m[DISCORD_MODE.len()..].to_string();
            job(Box::new(move || share_discord_items(&name)), Vec::new())
        }
        "quick" => ready(quick_items_with(switch_items(c, root, true))),
        "clipboard" => ready(clipboard_items()),
        "tailscale" => job(Box::new(tailscale_items), Vec::new()),
        "displays" => job(Box::new(display_items), Vec::new()),
        "power" => job(Box::new(power_items), Vec::new()),
        "windows" => ready(window_items(c, root)),
        // Dedicated web search: the provider rows are the whole list and are
        // built from the query, including when it is empty.
        "search" | "wifi" | "wired" => ready(Vec::new()),
        "keys" => job(Box::new(keys_items), Vec::new()),
        "manual" => job(Box::new(manual::manual_items), Vec::new()),
        "emoji" => ready(emoji_items()),
        "colors" => ready(colors_items()),
        // The rows come from the query in a worker; see `files`.
        "files" => ready(Vec::new()),
        "settings" => ready(settings_items()),
        "themes" => job(Box::new(theme_items), Vec::new()),
        "timing" => job(Box::new(timing_items), Vec::new()),
        "input" => job(Box::new(input_items), Vec::new()),
        "bar" => job(Box::new(bar::bar_items), Vec::new()),
        "screensaver" => job(Box::new(screensaver::screensaver_items), Vec::new()),
        "demos" => job(Box::new(demos::demos_items), Vec::new()),
        "modes" => job(Box::new(workmodes::modes_items), Vec::new()),
        // The rows of the last open at once, NIRUREMOTE's answer after.
        "remote" => job(Box::new(remote::provider_items), remote::cached_items()),
        m if m.starts_with(remote::MENU) => ready(remote::menu_items(&m[remote::MENU.len()..])),
        "sound" => ready(sound_items(None, None, Some("Loading audio…"))),
        "health" => job(Box::new(health_provider_items), health_static_items()),
        _ => job(Box::new(saved_action_rows), app_items(desktop::discover())),
    }
}

pub(crate) fn start_provider_job(job: ProviderJob) -> Receiver<Vec<Item>> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let _ = tx.send(job());
    });
    rx
}

//! The launcher's single-instance and lock-screen handoff names, from the
//! NIRUX registry (`nirux-ipc`).
//!
//! The launcher owns `_NIRULAUNCHER_SELECTION` while it is open, so a second
//! launcher brings it forward (`_NIRULAUNCHER_ACTIVATE`) and NIRULOCK can ask
//! it to close (`_NIRULAUNCHER_LOCK`). Releases before 0.25 misspelt these as
//! `_NIRULANCHER_*`; for one release the old names are owned and honoured as
//! well, so older and newer launchers and lock screens keep working together.

use crate::Result;
use nirux_ipc::{prop, Atoms, Prop};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{Atom, ConnectionExt as _, Window};
use x11rb::rust_connection::RustConnection;

/// `(selection, activate, lock)` under the current and the deprecated names.
const NAMES: [(Prop, Prop, Prop); 2] = [
    (
        prop::LAUNCHER_SELECTION,
        prop::LAUNCHER_ACTIVATE,
        prop::LAUNCHER_LOCK,
    ),
    (
        prop::LEGACY_LAUNCHER_SELECTION,
        prop::LEGACY_LAUNCHER_ACTIVATE,
        prop::LEGACY_LAUNCHER_LOCK,
    ),
];

pub(crate) struct Handoff {
    atoms: Atoms,
}

impl Handoff {
    pub(crate) fn new(c: &RustConnection) -> Result<Self> {
        Ok(Self {
            atoms: Atoms::new(c).map_err(|e| e.to_string())?,
        })
    }

    /// When a launcher is already open, ask it to come forward (in the
    /// spelling it understands) and return `true`.
    pub(crate) fn activate_running(&self, c: &RustConnection) -> Result<bool> {
        for (selection, activate, _) in NAMES {
            if let Some(owner) = self
                .atoms
                .selection_owner(c, selection)
                .map_err(|e| e.to_string())?
            {
                let _ = self.atoms.send_message(c, owner, activate, [1, 0, 0, 0, 0]);
                c.flush()?;
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Whether a launcher (or a `--dmenu` menu) owns either name now.
    pub(crate) fn is_running(&self, c: &RustConnection) -> Result<bool> {
        for (selection, _, _) in NAMES {
            if self
                .atoms
                .selection_owner(c, selection)
                .map_err(|e| e.to_string())?
                .is_some()
            {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Own both names with `win`.
    pub(crate) fn claim(&self, c: &RustConnection, win: Window) -> Result<()> {
        for (selection, _, _) in NAMES {
            c.set_selection_owner(win, self.atoms.get(selection), x11rb::CURRENT_TIME)?;
        }
        Ok(())
    }

    /// Give both names up.
    pub(crate) fn release(&self, c: &RustConnection) {
        for (selection, _, _) in NAMES {
            let _ =
                c.set_selection_owner(x11rb::NONE, self.atoms.get(selection), x11rb::CURRENT_TIME);
        }
    }

    /// A close request from the lock screen, under either name.
    pub(crate) fn is_lock(&self, atom: Atom) -> bool {
        NAMES.iter().any(|(_, _, lock)| self.atoms.is(atom, *lock))
    }

    /// A request from a second launcher to come forward, under either name.
    pub(crate) fn is_activate(&self, atom: Atom) -> bool {
        NAMES
            .iter()
            .any(|(_, activate, _)| self.atoms.is(atom, *activate))
    }
}

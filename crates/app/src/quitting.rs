//! ⌘Q (`oyez-quit`, `docs/plans/background-agents.md`): it quits at once unless something works
//! that quitting would stop, in any vault open; then the window shown asks first.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use gpui::{App, Entity};
use oyez_core::live::Live;

use crate::away::{Leave, leave};
use crate::vault_model::VaultModel;
use crate::vaults::Vaults;

/// ⌘Q, from its keys or the app menu: the window shown asks first, over every vault open; with no
/// window to ask in, oyez quits.
pub fn ask(cx: &mut App) {
    let Some(vaults) = cx.try_global::<Vaults>() else {
        leave(Leave::Quit, cx);
        return;
    };
    let shown = vaults.shown().and_then(|open| open.workspace.clone());
    let live = everything(cx);
    let asked = shown.is_some_and(|(window, workspace)| {
        window.update(cx, |_, window, cx| workspace.update(cx, |w, cx| w.ask_to_quit(live, window, cx))).is_ok()
    });
    if !asked {
        leave(Leave::Quit, cx);
    }
}

/// What works and waits in every vault open.
pub fn everything(cx: &App) -> Live {
    let Some(vaults) = cx.try_global::<Vaults>() else { return Live::default() };
    let all: Vec<(PathBuf, Entity<VaultModel>)> =
        vaults.all().iter().map(|open| (open.root.clone(), open.model.clone())).collect();
    gather(all.iter().map(|(root, model)| (root.as_path(), model)), cx)
}

/// What works and waits in `vaults`, each by its folder: their agents, and their tasks' hooks
/// running.
pub fn gather<'a>(vaults: impl IntoIterator<Item = (&'a Path, &'a Entity<VaultModel>)>, cx: &App) -> Live {
    let now = SystemTime::now();
    let mut live = Live::default();
    for (root, model) in vaults {
        let model = model.read(cx);
        live.add_agents(root, model.agents().read(cx).agents(), now);
        for (task, column, hook, since) in model.hooks_running() {
            live.add_hooks(root, task.clone(), column, &hook, since, now);
        }
    }
    live
}

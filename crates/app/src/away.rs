//! Leaving the window (`docs/plans/background-agents.md`): quitting, keeping the agents working
//! with the window closed and oyez in the menu bar, and coming back. What each does to the platform
//! is a global the app may replace, so tests record it instead of hiding their window.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use gpui::{ActivationPolicy, App, Entity, Global, Subscription};
use oyez_core::live::Kind;
use oyez_core::space::PaneId;
use oyez_core::task::TaskId;

use crate::agents_model::AgentsModel;
use crate::menu_bar;
use crate::quitting;
use crate::vault_model::VaultModel;
use crate::vaults::Vaults;

/// What is asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leave {
    /// Every agent and hook stops, and oyez quits.
    Quit,
    /// The window closes; oyez leaves the Dock and stays in the menu bar, its agents working.
    KeepWorking,
    /// The window again, as it was, and oyez back in the Dock.
    ComeBack,
}

/// Does what is asked: what the app does, or what a test puts in its place.
pub type Call = Rc<dyn Fn(Leave, &mut App)>;

/// The way of leaving the app uses, when not the platform's own.
#[derive(Clone)]
pub struct Leaving(pub Call);

impl Global for Leaving {}

/// oyez's state: away (its window closed, in the menu bar), or here; while away, the vaults it
/// follows into the menu bar, and where each row of its menu goes.
#[derive(Default)]
struct Away {
    away: bool,
    following: Vec<Subscription>,
    rows: Vec<(PathBuf, TaskId, Option<PaneId>)>,
}

impl Global for Away {}

/// Whether the window is closed and oyez is in the menu bar.
pub fn is_away(cx: &App) -> bool {
    cx.try_global::<Away>().is_some_and(|away| away.away)
}

/// Leaves as asked; keeping them working while away, or coming back while here, is nothing.
pub fn leave(leave: Leave, cx: &mut App) {
    let away = is_away(cx);
    match leave {
        Leave::KeepWorking if away => return,
        Leave::ComeBack if !away => return,
        Leave::KeepWorking => cx.default_global::<Away>().away = true,
        Leave::ComeBack => cx.set_global(Away::default()),
        Leave::Quit => {}
    }
    match cx.try_global::<Leaving>().map(|leaving| leaving.0.clone()) {
        Some(call) => call(leave, cx),
        None => on_platform(leave, cx),
    }
}

/// What each asks of macOS: away, the windows hidden and oyez an accessory app (no Dock icon, no
/// app menu), in the menu bar; back, a regular app again, its window in front.
fn on_platform(leave: Leave, cx: &mut App) {
    match leave {
        Leave::Quit => cx.quit(),
        Leave::KeepWorking => {
            cx.hide();
            cx.set_activation_policy(ActivationPolicy::Accessory);
            follow(cx);
        }
        Leave::ComeBack => {
            // Next turn, not now: this may be its own menu's action, whose target the item holds.
            cx.spawn(async |cx| {
                if !cx.update(|cx| is_away(cx)) {
                    menu_bar::hide();
                }
            })
            .detach();
            cx.set_activation_policy(ActivationPolicy::Regular);
            unhide();
            cx.activate(true);
            let shown = cx.try_global::<Vaults>().and_then(|vaults| vaults.shown()?.workspace.clone());
            if let Some((window, _)) = shown {
                let _ = window.update(cx, |_, window, _| window.activate_window());
            }
        }
    }
}

/// The menu bar item, following every vault's agents and hooks while away: drawn again when one
/// changes (never polled), its menu filled as it opens.
fn follow(cx: &mut App) {
    let menu = cx.to_async();
    menu_bar::show(Rc::new(move |event| menu.update(|cx| on_menu(event, cx))));
    let followed: Vec<(Entity<VaultModel>, Entity<AgentsModel>)> = cx
        .try_global::<Vaults>()
        .map(|vaults| {
            vaults.all().iter().map(|open| (open.model.clone(), open.model.read(cx).agents().clone())).collect()
        })
        .unwrap_or_default();
    let mut following = Vec::new();
    for (model, agents) in followed {
        following.push(cx.observe(&model, |_, cx| draw(cx)));
        following.push(cx.observe(&agents, |_, cx| draw(cx)));
    }
    cx.default_global::<Away>().following = following;
    draw(cx);
}

/// The item as things are now.
fn draw(cx: &mut App) {
    let counts = quitting::everything(cx).counts();
    menu_bar::set(&counts.shown(), &format!("oyez: {}", counts.line()), !cx.reduce_motion());
}

/// What the item's menu asks: filled as it opens; a row brings the window back at its pane (or its
/// task), switching to its vault; Open oyez, the window as it was; Stop agents and quit.
fn on_menu(event: menu_bar::Event, cx: &mut App) {
    match event {
        menu_bar::Event::Opening => {
            let live = quitting::everything(cx);
            let rows = live.rows();
            let said: Vec<(Kind, String, String)> = rows
                .iter()
                .map(|row| {
                    let (task, what) = row.menu_words();
                    (row.kind, task, what)
                })
                .collect();
            cx.default_global::<Away>().rows =
                rows.iter().map(|row| (row.vault.clone(), row.task.clone(), row.pane)).collect();
            menu_bar::fill(&live.counts().line(), &said, !cx.reduce_motion());
        }
        menu_bar::Event::Open(index) => {
            let row = cx.try_global::<Away>().and_then(|away| away.rows.get(index).cloned());
            leave(Leave::ComeBack, cx);
            if let Some((vault, task, pane)) = row {
                go_to(&vault, task, pane, cx);
            }
        }
        menu_bar::Event::OpenOyez => leave(Leave::ComeBack, cx),
        menu_bar::Event::Quit => leave(Leave::Quit, cx),
    }
}

/// The window shows `vault`, at `task`'s space, `pane` focused when there is one.
fn go_to(vault: &Path, task: TaskId, pane: Option<PaneId>, cx: &mut App) {
    let Some((window, _)) = cx.try_global::<Vaults>().and_then(|vaults| vaults.shown()?.workspace.clone()) else {
        return;
    };
    let vault = vault.to_path_buf();
    let _ = window.update(cx, |_, window, cx| {
        crate::vaults::switch(&vault, window, cx);
        let workspace = cx.try_global::<Vaults>().and_then(|vaults| vaults.shown()?.workspace.clone());
        if let Some((_, workspace)) = workspace {
            workspace.update(cx, |workspace, cx| match pane {
                Some(pane) => workspace.open_task_at(task, pane, window, cx),
                None => workspace.open_task(&task, window, cx),
            });
        }
    });
}

/// The windows `hide` hid, shown again.
#[cfg(target_os = "macos")]
fn unhide() {
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSApplication;
    let Some(main_thread) = MainThreadMarker::new() else { return };
    NSApplication::sharedApplication(main_thread).unhide(None);
}

#[cfg(not(target_os = "macos"))]
fn unhide() {}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::TestAppContext;
    use std::cell::RefCell;

    #[gpui::test]
    fn oyez_is_away_from_keeping_them_working_until_it_comes_back(cx: &mut TestAppContext) {
        let asked = Rc::new(RefCell::new(Vec::new()));
        let record = asked.clone();
        cx.update(|cx| cx.set_global(Leaving(Rc::new(move |leave, _| record.borrow_mut().push(leave)))));
        cx.update(|cx| {
            assert!(!is_away(cx));
            leave(Leave::ComeBack, cx);
            assert!(asked.borrow().is_empty(), "not away: launching oyez again changes nothing");
            leave(Leave::KeepWorking, cx);
            assert!(is_away(cx));
            leave(Leave::KeepWorking, cx);
            leave(Leave::ComeBack, cx);
            assert!(!is_away(cx));
        });
        assert_eq!(*asked.borrow(), [Leave::KeepWorking, Leave::ComeBack], "once each");
    }
}

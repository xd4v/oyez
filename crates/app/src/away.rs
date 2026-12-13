//! Leaving the window (`docs/plans/background-agents.md`): quitting, keeping the agents working
//! with the window closed and oyez in the menu bar, and coming back. What each does to the platform
//! is a global the app may replace, so tests record it instead of hiding their window.

use std::rc::Rc;

use gpui::{ActivationPolicy, App, Global};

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

/// oyez's state: away (its window closed, in the menu bar), or here.
#[derive(Default)]
struct Away(bool);

impl Global for Away {}

/// Whether the window is closed and oyez is in the menu bar.
pub fn is_away(cx: &App) -> bool {
    cx.try_global::<Away>().is_some_and(|away| away.0)
}

/// Leaves as asked; keeping them working while away, or coming back while here, is nothing.
pub fn leave(leave: Leave, cx: &mut App) {
    let away = is_away(cx);
    match leave {
        Leave::KeepWorking if away => return,
        Leave::ComeBack if !away => return,
        Leave::KeepWorking => cx.set_global(Away(true)),
        Leave::ComeBack => cx.set_global(Away(false)),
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
        }
        Leave::ComeBack => {
            cx.set_activation_policy(ActivationPolicy::Regular);
            unhide();
            cx.activate(true);
            let shown = cx.try_global::<crate::vaults::Vaults>().and_then(|vaults| vaults.shown()?.workspace.clone());
            if let Some((window, _)) = shown {
                let _ = window.update(cx, |_, window, _| window.activate_window());
            }
        }
    }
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

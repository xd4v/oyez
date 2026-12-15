//! Telling you of a new oyez (`docs/plans/app-updates.md`): the app's side of `core::updates`.
//! A release checks the signed feed a minute after launch and daily after, and **Check for
//! updates** (the app menu, the palette) checks now; the status bar says what is out, and its
//! *update* runs Homebrew or opens GitHub's release page. The signature is checked by the
//! system (the Security framework), so no cryptography of ours.

use std::path::Path;
use std::ptr;

use gpui::{
    App, Global, InteractiveElement, IntoElement, ParentElement, SharedString, StatefulInteractiveElement, Styled,
    Window, WindowId, div, prelude::FluentBuilder, px,
};
use objc2_core_foundation::{CFData, CFDictionary, CFRetained, CFString};
use objc2_security::{
    SecKey, kSecAttrKeyClass, kSecAttrKeyClassPublic, kSecAttrKeyType, kSecAttrKeyTypeECSECPrimeRandom,
    kSecKeyAlgorithmECDSASignatureMessageX962SHA256,
};
use oyez_core::install;
use oyez_core::updates::{self as core, Checked, FEED_KEYS, Installed, Release, Update, Version};

use crate::theme::{colour, layout, text};

gpui::actions!(updates, [CheckForUpdates]);

/// The version running, as Cargo built it.
const RUNNING: &str = env!("CARGO_PKG_VERSION");

/// What the status bar says of updates.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Line {
    /// A newer release: `oyez 0.4 is out · update`.
    Out(Release),
    /// In the quiet tone, the answer to Check for updates: up to date, or not reached. It fades.
    Answer(String),
    /// In the quiet tone: up to date or not reached (asked), updating, installed, not yet.
    Quiet(String),
    /// In coral: a feed refused, Homebrew failing, or a restart that could not start.
    Failed(String),
    /// A newer oyez on disk, Homebrew done: `oyez 0.4 installed · restart`.
    Installed(Version),
    /// *restart* clicked with something working it would stop: what, then `restart anyway?`.
    RestartAsks { to: Version, said: String },
    /// In coral, an update that failed, why, then *download*: the release's page, to do it by hand.
    NotUpdated(String),
}

/// How *update* goes.
#[derive(Clone, Debug, PartialEq, Eq)]
enum How {
    /// Homebrew runs this.
    Homebrew(String),
    /// oyez puts the release's DMG in place itself.
    Itself(core::Dmg),
}

/// How *update* goes for a copy that came as `came`, to `release`; `None` opens its page in the
/// browser, as for a feed from before it named its DMG.
fn how(came: Installed, release: &Release) -> Option<How> {
    match (came.update(), &release.dmg) {
        (Update::Run(brew), _) => Some(How::Homebrew(brew)),
        (Update::Itself, dmg) => dmg.clone().map(How::Itself),
    }
}

/// How *update* goes now: `None`, its page, until how this copy came is known.
fn how_now(state: &State, release: &Release) -> Option<How> {
    how(state.came?, release)
}

/// Where updates stand, for the status bar.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct State {
    line: Option<Line>,
    /// Homebrew is updating oyez: checks wait for it.
    updating: bool,
    /// The version Homebrew put on disk, for the next launch.
    installed: Option<Version>,
    /// How this copy came: known once looked at, off the UI thread.
    came: Option<Installed>,
    /// A check fetching the feed, and whether it was asked.
    checking: Option<bool>,
    /// Where the pointer is on a release out: what it brings shows while it is on either.
    pointer: Pointer,
    /// oyez is restarting: quitting, the new one opened once it is gone.
    restarting: bool,
}

impl State {
    /// *update* clicked: whether to start it, which is not while one runs.
    fn begin_update(&mut self) -> bool {
        !std::mem::replace(&mut self.updating, true)
    }

    /// *restart* clicked: whether to start it, which is not while one is on its way, so a double
    /// click opens one new oyez.
    fn begin_restart(&mut self) -> bool {
        !std::mem::replace(&mut self.restarting, true)
    }

    /// The restart could not start: oyez stays, and it can be tried again.
    fn restart_failed(&mut self) {
        self.restarting = false;
    }
}

/// Whether the pointer is on the status bar's `is out · update`, and on the card above it, in
/// the window it is in: one vault's window, the others' status bars as they were.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Pointer {
    window: Option<WindowId>,
    on_line: bool,
    on_card: bool,
}

/// What of a release out the pointer can be on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Over {
    Line,
    Card,
}

impl Global for State {}

impl State {
    /// A check asked to start (`asked` from the menu or palette): whether to fetch, which is not
    /// while one runs; that one then answers as asked.
    fn begin_check(&mut self, asked: bool) -> bool {
        match &mut self.checking {
            Some(running) => {
                *running |= asked;
                false
            }
            None => {
                self.checking = Some(asked);
                true
            }
        }
    }

    /// The check running ended: whether it was asked, by anyone meanwhile.
    fn end_check(&mut self, asked: bool) -> bool {
        self.checking.take().unwrap_or(false) || asked
    }

    /// The status bar says `line`: a line that changed forgets where the pointer was, as what it
    /// was on is gone.
    fn say(&mut self, line: Option<Line>) {
        if self.line != line {
            self.pointer = Pointer::default();
        }
        self.line = line;
    }

    /// The pointer came onto `over` (`on`) or left it, in `window`: whether what shows changed.
    fn point(&mut self, window: WindowId, over: Over, on: bool) -> bool {
        let was = self.pointer;
        if self.pointer.window != Some(window) {
            // A leave from a window it already left; or the pointer come into another.
            if !on {
                return false;
            }
            self.pointer = Pointer { window: Some(window), ..Pointer::default() };
        }
        match over {
            Over::Line => self.pointer.on_line = on,
            Over::Card => self.pointer.on_card = on,
        }
        self.pointer != was
    }

    /// The release out whose card shows in `window`: the pointer on its line or on the card.
    fn card(&self, window: WindowId) -> Option<&Release> {
        let Some(Line::Out(release)) = &self.line else { return None };
        let pointer = self.pointer;
        (pointer.window == Some(window) && (pointer.on_line || pointer.on_card)).then_some(release)
    }
}

/// What the status bar says once a check found `checked`: the line as it stands while an update
/// runs or once one is installed (a check cannot undo them), else what the check says; a check
/// of its own that has nothing to say leaves the line as it was.
fn after_check(state: &State, checked: Checked, asked: bool) -> Option<Line> {
    let newer_than_installed = |release: &Release| state.installed.is_none_or(|there| release.version > there);
    if state.updating {
        return state.line.clone();
    }
    match checked {
        Checked::Out(release) if newer_than_installed(&release) => Some(Line::Out(release)),
        _ if state.installed.is_some() => state.line.clone(),
        Checked::UpToDate | Checked::Refused(_) if !asked => None,
        _ => checked.said(asked).map(Line::Answer).or_else(|| state.line.clone()),
    }
}

/// What *restart* to `to` does with `counts` working and waiting: `None` restarts at once, else
/// the line asking first.
fn on_restart(to: Version, counts: oyez_core::live::Counts) -> Option<Line> {
    (counts.working + counts.hooks > 0).then(|| Line::RestartAsks { to, said: core::restart_asks_said(counts) })
}

/// Starts: looks how this copy came and, in a release, checks a minute after launch and every
/// day after. **Check for updates** checks now, in any build.
pub fn start(cx: &mut App) {
    cx.set_global(State::default());
    cx.on_action(|_: &CheckForUpdates, cx| check(true, cx));
    if let (true, Some(how)) = (cfg!(debug_assertions), std::env::var("OYEZ_SHOW_UPDATE").ok()) {
        let running = Version::parse(RUNNING).unwrap_or(Version { major: 0, minor: 0, patch: 0 });
        set_line(Some(Line::Out(pretend(running, &how))), cx);
    }
    let looking = cx.background_executor().spawn(async { came_here() });
    cx.spawn(async move |cx| {
        let came = looking.await;
        cx.update(|cx| cx.global_mut::<State>().came = Some(came));
    })
    .detach();
    if !is_release() {
        return;
    }
    cx.spawn(async move |cx| {
        let mut wait = core::CHECK_AFTER_LAUNCH;
        loop {
            cx.background_executor().timer(wait).await;
            // Settings › General's switch, as it stands at each check: off, only asking checks.
            cx.update(|cx| {
                if crate::prefs::general(cx).check_updates {
                    check(false, cx);
                }
            });
            wait = core::CHECK_EVERY;
        }
    })
    .detach();
}

/// How this copy came, looked at on disk (off the UI thread).
fn came_here() -> Installed {
    // A development build can update as a download without Homebrew would, to try it.
    let asked = std::env::var("OYEZ_UPDATE_AS").ok().filter(|_| cfg!(debug_assertions));
    came_as(core::installed(|path| path.exists()), asked.as_deref())
}

/// How a copy came, as a development build run with `OYEZ_UPDATE_AS=itself` takes it: a download
/// on a Mac without Homebrew, so oyez puts the release in place itself, wherever it runs.
fn came_as(found: Installed, asked: Option<&str>) -> Installed {
    match asked {
        Some("itself") => Installed::Download { brew: None },
        _ => found,
    }
}

/// A release out, for a development build run with `OYEZ_SHOW_UPDATE` (David, 13 December 2026:
/// the card seen before any feed is newer): `1`, the two releases `oyez-update-hover` draws;
/// `many`, the feed's twenty earlier ones and older beyond; `real`, a release out with its DMG
/// (`TRY_WITH`), to update to for real (David, 14 December 2026: "I'd like to try it first").
fn pretend(running: Version, how: &str) -> Release {
    if how == "real" {
        let (version, sha256) = core::TRY_WITH;
        let version = Version::parse(version).unwrap_or(running);
        let notes = format!("{}{version}", core::NOTES);
        let headline = "The release out, to update to for real".into();
        let dmg = Some(core::Dmg::of(&version.to_string(), sha256));
        return Release { version, headline, notes, earlier: vec![], dmg };
    }
    let minor = |ahead: u32| Version { minor: running.minor + ahead, patch: 0, ..running };
    let (latest, earlier) = match how {
        "many" => {
            let earlier = (1..=core::EARLIER as u32).rev().map(|ahead| core::Earlier {
                version: minor(ahead),
                headline: format!("What {} brings", minor(ahead)),
            });
            (minor(core::EARLIER as u32 + 1), earlier.collect())
        }
        _ => {
            let earlier = vec![core::Earlier { version: minor(1), headline: "Reorder your boards".into() }];
            (minor(2), earlier)
        }
    };
    Release {
        version: latest,
        headline: "Agents keep working when the app quits, a clearer Agents settings page, and every board opens \
                   where you left it, its card still selected"
            .into(),
        notes: format!("{}{latest}", core::NOTES),
        earlier,
        dmg: None,
    }
}

/// Checks now, as Check for updates does: Settings › General's *check now*.
pub fn check_now(cx: &mut App) {
    check(true, cx);
}

/// How this copy came, once looked at: Settings › General says how it updates.
pub fn came(cx: &App) -> Option<Installed> {
    cx.try_global::<State>().and_then(|state| state.came)
}

/// The version running, as Settings › General says it.
pub fn running() -> &'static str {
    RUNNING
}

/// Whether this is a release, the only build that checks on its own.
fn is_release() -> bool {
    use objc2_foundation::NSBundle;
    NSBundle::mainBundle().bundleIdentifier().is_some_and(|id| id.to_string() == core::RELEASE_IDENTIFIER)
}

/// Fetches the feed off the UI thread and says what it found; `asked` from the menu or palette.
fn check(asked: bool, cx: &mut App) {
    let Some(running) = Version::parse(RUNNING) else { return };
    if !cx.global_mut::<State>().begin_check(asked) {
        return;
    }
    let fetching = cx.background_executor().spawn(async move {
        let fetched = core::fetch(RUNNING);
        core::checked(running, fetched, verifies)
    });
    cx.spawn(async move |cx| {
        let checked = fetching.await;
        cx.update(|cx| {
            let asked = cx.global_mut::<State>().end_check(asked);
            let line = after_check(cx.global::<State>(), checked, asked);
            set_line(line, cx);
        });
    })
    .detach();
}

fn set_line(line: Option<Line>, cx: &mut App) {
    match &line {
        Some(Line::Answer(_)) => fade(line.clone(), None, cx),
        Some(Line::RestartAsks { to, .. }) => fade(line.clone(), Some(Line::Installed(*to)), cx),
        _ => {}
    }
    cx.global_mut::<State>().say(line);
    cx.refresh_windows();
}

/// An answer, or a restart asking, goes once seen for as long as a pull's note stays (you just
/// asked, so it is seen), unless something else was said meanwhile; `then` is said in its place.
fn fade(said: Option<Line>, then: Option<Line>, cx: &mut App) {
    cx.spawn(async move |cx| {
        cx.background_executor().timer(oyez_core::sync::PULLED_FADE).await;
        cx.update(|cx| {
            if cx.global::<State>().line == said {
                set_line(then, cx);
            }
        });
    })
    .detach();
}

/// *update*: Homebrew, or oyez putting the release in place itself, off the UI thread and said
/// as it goes; a failure offers the release's page. A feed naming no DMG opens that page.
fn update(release: &Release, cx: &mut App) {
    let to = release.version;
    let Some(how) = how_now(cx.global::<State>(), release) else {
        cx.open_url(core::LATEST);
        return;
    };
    if !cx.global_mut::<State>().begin_update() {
        return;
    }
    set_line(Some(Line::Quiet(core::updating_said(to))), cx);
    let updating = cx.background_executor().spawn(async move {
        let updated = match how {
            How::Homebrew(brew) => core::upgrade(&oyez_core::machine::login_shell(), &brew),
            How::Itself(dmg) => itself(&dmg, to),
        };
        // A download Homebrew took is Homebrew's from now on: Settings says so.
        (updated.map(|()| on_disk()), came_here())
    });
    cx.spawn(async move |cx| {
        let (updated, came): (Result<Option<Version>, String>, Installed) = updating.await;
        cx.update(|cx| {
            let state = cx.global_mut::<State>();
            state.updating = false;
            state.came = Some(came);
            let line = match updated {
                Ok(Some(there)) if there >= to => {
                    state.installed = Some(there);
                    Line::Installed(there)
                }
                Ok(_) => Line::Quiet(core::not_yet_said(to)),
                Err(why) => Line::NotUpdated(why),
            };
            set_line(Some(line), cx);
        });
    })
    .detach();
}

/// oyez puts the release's `dmg` in place of the copy running, when it can (`core::install`).
fn itself(dmg: &core::Dmg, to: Version) -> Result<(), String> {
    let exe = std::env::current_exe()
        .map_err(|e| oyez_core::say!("oyez could not update itself: it could not tell where it is ({e})."))?;
    let app = core::bundle_of(&exe).ok_or_else(|| {
        oyez_core::say!("oyez could not update itself: it does not run from an app. Download the update by hand.")
    })?;
    if let Some(blocked) = install::blocked(app, install::writable) {
        return Err(blocked.said());
    }
    let home = std::env::home_dir().ok_or_else(|| {
        oyez_core::say!("oyez could not update itself: this Mac gives no home folder to download it to.")
    })?;
    install::update(dmg, to, app, &home.join("Library/Caches/oyez/updates"), RUNNING)
}

/// *restart*: oyez quits and opens again from its bundle, the new version; with something
/// working that quitting would stop, the line asks first.
fn restart(to: Version, cx: &mut App) {
    match on_restart(to, crate::quitting::everything(cx).counts()) {
        Some(asks) => set_line(Some(asks), cx),
        None => restart_now(cx),
    }
}

/// Quits, the new oyez opened once this one is gone; what stops it is said, and it stays.
fn restart_now(cx: &mut App) {
    if !cx.global_mut::<State>().begin_restart() {
        return;
    }
    let reopening = cx.background_executor().spawn(async { reopen_when_gone() });
    cx.spawn(async move |cx| {
        let reopening = reopening.await;
        cx.update(|cx| match reopening {
            Ok(()) => crate::away::leave(crate::away::Leave::Quit, cx),
            Err(why) => {
                cx.global_mut::<State>().restart_failed();
                let said = oyez_core::say!("oyez could not open again ({why}): quit it, then open it yourself.");
                set_line(Some(Line::Failed(said)), cx);
            }
        });
    })
    .detach();
}

/// Has the system open this app's bundle again once this process is gone (`open -n`: a new one,
/// never this one on its way out).
fn reopen_when_gone() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let app = core::bundle_of(&exe).ok_or_else(|| oyez_core::say!("it does not run from an app"))?;
    let app = app.to_string_lossy().into_owned();
    let mut waiting = core::when_gone(&["/usr/bin/open", "-n", &app]).map_err(|e| e.to_string())?;
    // Held until oyez exits: the system closing it is what opens the new one.
    std::mem::forget(waiting.stdin.take());
    Ok(())
}

/// The version of the bundle this app runs from, as it is on disk now.
fn on_disk() -> Option<Version> {
    let exe = std::env::current_exe().ok()?;
    let plist = exe.parent()?.parent()?.join("Info.plist");
    core::bundle_version(&std::fs::read_to_string(Path::new(&plist)).ok()?)
}

/// The status bar's line of updates in coral, at its left, when there is one.
pub fn failed_element(view: gpui::EntityId, window: &Window, cx: &App) -> Option<gpui::AnyElement> {
    // Its words, then download (the release's page, to do it by hand), and what a tool printed
    // behind copy output.
    let (said, download) = match cx.try_global::<State>()?.line.clone()? {
        Line::Failed(said) => (said, false),
        Line::NotUpdated(said) => (said, true),
        _ => return None,
    };
    let trouble = oyez_core::words::Trouble::read(&said);
    let act: crate::trouble::Act = std::rc::Rc::new(|_, cx| cx.open_url(core::LATEST));
    let download = download.then(|| crate::trouble::Action { label: "download", act });
    let element =
        crate::trouble::element(&trouble, "update-failed".into(), view, download.into_iter().collect(), window, cx);
    Some(element)
}

/// The status bar's line of updates in the quiet tone, at its right, when there is one; a release
/// out has its *update*, in blue, and under the pointer what it brings (`oyez-update-hover`).
pub fn quiet_element(window: &Window, cx: &App) -> Option<gpui::AnyElement> {
    let state = cx.try_global::<State>()?;
    let said = div().debug_selector(|| "update-said".into()).text_color(colour::TEXT_SECONDARY);
    let release = match state.line.clone()? {
        Line::Failed(_) | Line::NotUpdated(_) => return None,
        Line::Quiet(words) | Line::Answer(words) => return Some(said.child(words).into_any_element()),
        Line::Installed(to) => {
            let restart = you_link("update-restart", "restart").on_click(move |_, _, cx| restart(to, cx));
            return Some(fact_then(said.child(core::installed_said(to)), restart));
        }
        Line::RestartAsks { said: what, .. } => {
            let anyway = link("update-restart-anyway", "restart anyway?", colour::FAILED);
            return Some(fact_then(said.child(what), anyway.on_click(|_, _, cx| restart_now(cx))));
        }
        Line::Out(release) => release,
    };
    let card = state.card(window.window_handle().window_id()).map(|release| brings_card(release, window));
    let to = release.version;
    let words = core::out_said(to);
    let element = div()
        .id("update-out")
        .relative()
        .flex()
        .items_center()
        .gap(px(layout::STATUS_BAR_GAP))
        .px(px(layout::UPDATE_LINE_PAD))
        .rounded(px(layout::RADIUS))
        .when(card.is_some(), |line| line.bg(colour::HOVER))
        .on_hover(|on: &bool, window, cx| point(window, Over::Line, *on, cx))
        .child(said.child(words))
        .child(div().text_color(colour::QUIET).child("\u{b7}"))
        .child(you_link("update-oyez", "update").on_click(move |_, _, cx| update(&release, cx)))
        // Above the line, its right edge a little past the line's.
        .children(card.map(|card| {
            let corner =
                gpui::anchored().anchor(gpui::Anchor::BottomRight).snap_to_window_with_margin(px(layout::MENU_BELOW));
            div()
                .absolute()
                .top_0()
                .right(px(-layout::UPDATE_CARD_RIGHT))
                .child(gpui::deferred(corner.child(card)).with_priority(1))
        }));
    Some(element.into_any_element())
}

/// What the status bar's right says, then what to do of it, after a middle dot.
fn fact_then(said: gpui::Div, action: gpui::Stateful<gpui::Div>) -> gpui::AnyElement {
    div()
        .flex()
        .items_center()
        .gap(px(layout::STATUS_BAR_GAP))
        .child(said)
        .child(div().text_color(colour::QUIET).child("\u{b7}"))
        .child(action)
        .into_any_element()
}

/// A word of the status bar's line to click, in `tone`.
fn link(id: &'static str, words: &'static str, tone: gpui::Rgba) -> gpui::Stateful<gpui::Div> {
    div().id(id).debug_selector(move || id.into()).cursor_pointer().text_color(tone).child(words)
}

/// A word of the status bar's line you act on: blue, lighter under the pointer.
fn you_link(id: &'static str, words: &'static str) -> gpui::Stateful<gpui::Div> {
    link(id, words, colour::YOU).hover(|link| link.text_color(colour::YOU_HOVER))
}

/// The pointer came onto `over` or left it, in `window`: redrawn when what shows changed.
fn point(window: &Window, over: Over, on: bool, cx: &mut App) {
    if cx.global_mut::<State>().point(window.window_handle().window_id(), over, on) {
        cx.refresh_windows();
    }
}

/// What `release` brings to this copy: `new since your <running>`, then each release above it,
/// newest first, a link to its notes; `earlier releases` when there are more than the feed lists.
fn brings_card(release: &Release, window: &Window) -> gpui::AnyElement {
    let Some(running) = Version::parse(RUNNING) else { return div().into_any_element() };
    let brings = core::brings(running, release);
    let row = |selector: String, notes: String| {
        let shown = selector.clone();
        div()
            .id(SharedString::from(selector))
            .debug_selector(move || shown)
            .flex()
            .items_baseline()
            .gap(px(layout::UPDATE_ROW_GAP))
            .py(px(layout::MENU_ITEM_PAD.0))
            .px(px(layout::MENU_ITEM_PAD.1))
            .rounded(px(layout::RADIUS))
            .cursor_pointer()
            .hover(|row| row.bg(colour::HOVER))
            .on_click(move |_, _, cx| {
                cx.global_mut::<State>().pointer = Pointer::default();
                cx.refresh_windows();
                cx.open_url(&notes);
            })
    };
    let arrow =
        || div().flex_none().ml_auto().text_size(px(text::META)).text_color(colour::TEXT_SECONDARY).child("\u{2197}");
    let rows = brings.rows.into_iter().map(|brought| {
        row(format!("update-brings-{}", brought.version), brought.notes)
            .child(div().flex_none().text_color(colour::TEXT_SECONDARY).child(brought.version.to_string()))
            .child(div().flex_1().min_w_0().child(brought.headline))
            .child(arrow())
    });
    let more = brings.more.then(|| {
        row("update-brings-earlier".into(), core::NOTES.into())
            .child(div().flex_1().text_color(colour::TEXT_SECONDARY).child("earlier releases"))
            .child(arrow())
    });
    let (top, sides, bottom) = layout::UPDATE_SINCE_PAD;
    let since = div()
        .pt(px(top))
        .px(px(sides))
        .pb(px(bottom))
        .text_size(px(text::META))
        .text_color(colour::TEXT_SECONDARY)
        .child(core::since_said(running));
    // As tall as the window has room for above the status bar; the rest scrolls.
    let room = window.viewport_size().height
        - px(layout::TITLE_BAR_HEIGHT + layout::STATUS_BAR_HEIGHT + layout::MENU_BELOW * 2.0);
    // A menu's panel, drawn without its shadow.
    let panel = crate::menu::surface(layout::UPDATE_CARD_WIDTH)
        .max_h(room)
        .child(since)
        .child(div().id("update-brings").flex().flex_col().min_h_0().overflow_y_scroll().children(rows).children(more));
    // Its reach down to the line, so the pointer goes from one to the other without leaving both;
    // it takes the pointer over what is under it, the card's own rows still under it.
    div()
        .id("update-card")
        .debug_selector(|| "update-card".into())
        .occlude()
        .on_hover(|on: &bool, window, cx| point(window, Over::Card, *on, cx))
        .pb(px(layout::STATUS_BAR_PAD.0 + layout::MENU_BELOW))
        .child(panel)
        .into_any_element()
}

/// Says `line` in the status bar, as a check or an update would: for tests of the window.
#[cfg(test)]
pub fn say(line: Line, cx: &mut App) {
    cx.set_global(State { line: Some(line), ..State::default() });
    cx.refresh_windows();
}

/// Whether `signature` (ECDSA P-256 over SHA-256, X9.62 DER) is of `line`'s bytes by one of the
/// feed's keys: what `core::updates::read` asks before it reads anything.
pub fn verifies(line: &[u8], signature: &[u8]) -> bool {
    verifies_with(FEED_KEYS, line, signature)
}

/// As `verifies`, with `keys` (uncompressed P-256 points, base64) in place of the app's own.
fn verifies_with(keys: &[&str], line: &[u8], signature: &[u8]) -> bool {
    let (line, signature) = (CFData::from_bytes(line), CFData::from_bytes(signature));
    keys.iter().filter_map(|key| public_key(key)).any(|key| {
        // SAFETY: the algorithm is the system's own constant, and a null error pointer asks for
        // no error object: a signature that does not verify is only `false`.
        unsafe {
            key.verify_signature(kSecKeyAlgorithmECDSASignatureMessageX962SHA256, &line, &signature, ptr::null_mut())
        }
    })
}

/// A feed key as the system holds it; `None` when it is not one.
fn public_key(key: &str) -> Option<CFRetained<SecKey>> {
    let point = oyez_core::base64::decode(key.as_bytes())?;
    // SAFETY: the attribute keys and values are the system's own `CFString` constants, as
    // `SecKeyCreateWithData` asks, and a null error pointer asks for no error object.
    unsafe {
        let attributes = CFDictionary::<CFString, CFString>::from_slices(
            &[kSecAttrKeyType, kSecAttrKeyClass],
            &[kSecAttrKeyTypeECSECPrimeRandom, kSecAttrKeyClassPublic],
        );
        SecKey::with_data(&CFData::from_bytes(&point), attributes.as_opaque(), ptr::null_mut())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Two keys made for these tests alone, their private halves thrown away once they had signed
    // `LINE`: never the feed's.
    const A: &str = "BOFNd4EzgJLsY/Jl2K8K1XwmYOuOhoNjae4WaYMPi8h7U2IlvJOooQmj1Rmv/FOUH3THKACTnji9bXYCySkj5jc=";
    const B: &str = "BOWW5SHf/dGg69+JyUHxz4uC+uBG5ajKmnXvHV1tM2/P/f8ncyWoMlo7//w2AgQjmjAWvvIy+5Eu1efJJU0HvRs=";
    const LINE: &str =
        r#"{"version":"0.4.0","headline":"Reorder kanban boards","notes":"https://oyez.sh/releases/0.4.0"}"#;
    const SIGNED_BY_A: &str =
        "MEQCIET50JyNwZobzOYX46mNRIgW1t5sk7jlp9Zk2+LFmqKuAiBhWDy/Hm5ok35bS/dv/MZn/H1Q2JOniMo2u3zLrJt4dw==";
    const SIGNED_BY_B: &str =
        "MEUCIBqEn8MCdz260ms5TN9Mc52umFjagpS2A8dJEc6IAYDGAiEA5fTiEqQnFZ63Qx6NMEtNTv3QTRm2QQOjs3cugKSZwDk=";

    fn bytes(base64: &str) -> Vec<u8> {
        oyez_core::base64::decode(base64.as_bytes()).unwrap()
    }

    #[test]
    fn a_line_signed_by_a_key_of_the_app_verifies_the_main_or_the_spare() {
        assert!(verifies_with(&[A, B], LINE.as_bytes(), &bytes(SIGNED_BY_A)));
        assert!(verifies_with(&[A, B], LINE.as_bytes(), &bytes(SIGNED_BY_B)), "the spare");
    }

    #[test]
    fn a_line_changed_or_signed_by_another_key_does_not() {
        let changed = LINE.replace("0.4.0", "9.9.9");
        assert!(!verifies_with(&[A, B], changed.as_bytes(), &bytes(SIGNED_BY_A)), "one change");
        assert!(!verifies_with(&[A], LINE.as_bytes(), &bytes(SIGNED_BY_B)), "a key the app does not hold");
        assert!(!verifies_with(&[], LINE.as_bytes(), &bytes(SIGNED_BY_A)), "no key");
    }

    #[test]
    fn what_is_not_a_signature_or_a_key_does_not_and_never_panics() {
        assert!(!verifies_with(&[A], LINE.as_bytes(), b""));
        assert!(!verifies_with(&[A], LINE.as_bytes(), b"not a signature"));
        assert!(!verifies_with(&["not*base64", "AAAA"], LINE.as_bytes(), &bytes(SIGNED_BY_A)));
    }

    #[test]
    fn the_feeds_own_keys_are_ones_the_system_takes() {
        // Not a signature of theirs (their private halves are not here): the system reads each
        // as a P-256 public key, so a feed they signed can verify.
        for key in FEED_KEYS {
            assert!(public_key(key).is_some(), "{key}");
        }
    }

    fn release(version: &str) -> Release {
        Release {
            version: Version::parse(version).unwrap(),
            headline: "Reorder kanban boards".into(),
            notes: "https://oyez.sh/releases/0.4.0".into(),
            earlier: vec![],
            dmg: None,
        }
    }

    #[test]
    fn a_check_says_what_it_found() {
        let idle = State::default();
        let out = after_check(&idle, Checked::Out(release("0.4.0")), false);
        assert_eq!(out, Some(Line::Out(release("0.4.0"))));
        let refused = after_check(&idle, Checked::Refused(core::Refused::NotVerified), false);
        assert_eq!(refused, None, "ignored, nothing yours to do: said only when asked");
        let refused = after_check(&idle, Checked::Refused(core::Refused::NotVerified), true);
        assert!(matches!(&refused, Some(Line::Answer(said)) if said.contains("did not verify")), "{refused:?}");
        let asked = after_check(&idle, Checked::UpToDate, true);
        assert_eq!(asked, Some(Line::Answer("oyez is up to date".into())), "an answer, which fades");
        let offline = after_check(&idle, Checked::Unreachable("Could not resolve host: oyez.sh".into()), true);
        assert_eq!(offline, Some(Line::Answer("oyez could not look for updates: this Mac seems offline.".into())));
    }

    #[test]
    fn a_check_of_its_own_with_nothing_to_say_leaves_the_line() {
        let shown = State { line: Some(Line::Out(release("0.4.0"))), ..State::default() };
        assert_eq!(after_check(&shown, Checked::Unreachable("offline".into()), false), shown.line, "tried again later");
        assert_eq!(after_check(&shown, Checked::UpToDate, false), None, "a release taken back goes");
    }

    const ONE: fn() -> WindowId = || WindowId::from(1);
    const TWO: fn() -> WindowId = || WindowId::from(2);

    #[test]
    fn what_a_release_brings_shows_while_the_pointer_is_on_its_line_or_its_card() {
        let mut state = State { line: Some(Line::Out(release("0.4.0"))), ..State::default() };
        assert_eq!(state.card(ONE()), None);
        assert!(state.point(ONE(), Over::Line, true));
        assert_eq!(state.card(ONE()), Some(&release("0.4.0")));
        state.point(ONE(), Over::Card, true);
        assert!(!state.point(ONE(), Over::Card, true), "no change, no redraw");
        state.point(ONE(), Over::Line, false);
        assert_eq!(state.card(ONE()), Some(&release("0.4.0")), "gone onto it");
        state.point(ONE(), Over::Card, false);
        assert_eq!(state.card(ONE()), None, "off both");
        state.point(ONE(), Over::Line, true);
        let quiet = State { line: Some(Line::Quiet("updating oyez to 0.4".into())), pointer: state.pointer, ..state };
        assert_eq!(quiet.card(ONE()), None, "only a release out has one");
    }

    #[test]
    fn what_a_release_brings_shows_only_in_the_window_the_pointer_is_in() {
        let mut state = State { line: Some(Line::Out(release("0.4.0"))), ..State::default() };
        state.point(ONE(), Over::Line, true);
        assert_eq!(state.card(TWO()), None, "another vault's window, its status bar as it was");
        state.point(TWO(), Over::Line, true);
        assert_eq!((state.card(ONE()), state.card(TWO()).is_some()), (None, true), "gone to the other");
        assert!(!state.point(ONE(), Over::Line, false), "the first window's leave, late, changes nothing");
        assert!(state.card(TWO()).is_some());
    }

    #[test]
    fn a_line_that_changes_forgets_where_the_pointer_was() {
        let mut state = State { line: Some(Line::Out(release("0.4.0"))), ..State::default() };
        state.point(ONE(), Over::Line, true);
        state.say(Some(Line::Out(release("0.4.0"))));
        assert!(state.card(ONE()).is_some(), "the same release found again stays shown");
        state.say(Some(Line::Quiet("updating oyez to 0.4".into())));
        state.say(Some(Line::Out(release("0.5.0"))));
        assert_eq!(state.card(ONE()), None, "not shown until the pointer comes to it");
    }

    #[test]
    fn a_development_build_can_show_a_release_out_as_the_mockup_draws_it() {
        let running = Version::parse("0.1.0").unwrap();
        let versions =
            |brings: &core::Brings| brings.rows.iter().map(|row| row.version.to_string()).collect::<Vec<_>>();
        let drawn = core::brings(running, &pretend(running, "1"));
        assert_eq!(versions(&drawn), ["0.3.0", "0.2.0"]);
        assert!(drawn.rows[0].headline.starts_with("Agents keep working when the app quits"));
        assert_eq!(drawn.rows[1].headline, "Reorder your boards");
        assert!(!drawn.more);
        let many = core::brings(running, &pretend(running, "many"));
        assert_eq!(many.rows.len(), core::EARLIER + 1);
        assert!(many.more, "ends with the earlier releases");
    }

    #[test]
    fn a_development_build_can_announce_the_real_release_its_dmg_named() {
        let real = pretend(Version::parse("0.1.1").unwrap(), "real");
        assert_eq!(real.version.to_string(), "0.1.1", "the release out, whatever runs");
        let dmg = real.dmg.expect("its DMG, to put in place");
        assert_eq!(dmg.url, "https://github.com/xd4v/oyez/releases/download/v0.1.1/oyez.dmg");
        assert_eq!(dmg.sha256, "b4859a3fe09f1faac56a6c9f8aa77a56362166f141a4a04ad34d6c8b8649feb5");
    }

    #[test]
    fn a_development_build_can_update_as_a_download_without_homebrew() {
        let brew = Installed::Download { brew: Some("/opt/homebrew/bin/brew") };
        assert_eq!(came_as(brew, Some("itself")), Installed::Download { brew: None });
        let cask = Installed::Homebrew { brew: "/opt/homebrew/bin/brew" };
        assert_eq!(came_as(cask, Some("itself")), Installed::Download { brew: None });
        assert_eq!(came_as(brew, None), brew, "as found");
        assert_eq!(came_as(brew, Some("other")), brew);
    }

    #[test]
    fn a_check_asked_while_one_runs_joins_it() {
        let mut state = State::default();
        assert!(state.begin_check(false), "the daily check starts");
        assert!(!state.begin_check(true), "asked meanwhile: no second fetch");
        assert!(state.end_check(false), "the one running answers as asked");
        assert!(state.begin_check(false), "and the next starts");
        assert!(!state.end_check(false));
    }

    #[test]
    fn a_check_never_undoes_an_update_running_or_done() {
        let updating =
            State { line: Some(Line::Quiet("updating oyez to 0.4".into())), updating: true, ..State::default() };
        assert_eq!(after_check(&updating, Checked::Out(release("0.4.0")), true), updating.line);
        let installed = State {
            line: Some(Line::Installed(Version::parse("0.4.0").unwrap())),
            installed: Version::parse("0.4.0"),
            ..State::default()
        };
        assert_eq!(after_check(&installed, Checked::Out(release("0.4.0")), false), installed.line);
        assert_eq!(after_check(&installed, Checked::UpToDate, true), installed.line);
        let newer = after_check(&installed, Checked::Out(release("0.5.0")), false);
        assert_eq!(newer, Some(Line::Out(release("0.5.0"))), "a newer one still is");
    }

    #[test]
    fn restart_is_at_once_with_nothing_working_and_asks_first_with_something_working() {
        let to = Version::parse("0.4.0").unwrap();
        let counts = |working, waiting, hooks| oyez_core::live::Counts { working, waiting, hooks };
        assert_eq!(on_restart(to, counts(0, 2, 0)), None, "waiting, they come back waiting");
        assert_eq!(on_restart(to, counts(2, 1, 0)), Some(Line::RestartAsks { to, said: "2 agents working".into() }));
        assert_eq!(on_restart(to, counts(0, 0, 1)), Some(Line::RestartAsks { to, said: "1 hook running".into() }));
    }

    #[test]
    fn a_restart_clicked_twice_opens_one_new_oyez() {
        let mut state = State::default();
        assert!(state.begin_restart(), "the first click restarts");
        assert!(!state.begin_restart(), "a second before oyez quits does nothing");
        state.restart_failed();
        assert!(state.begin_restart(), "one that could not start can be tried again");
    }

    fn with_dmg(version: &str) -> Release {
        let sha256 = "b4859a3fe09f1faac56a6c9f8aa77a56362166f141a4a04ad34d6c8b8649feb5".into();
        let url = format!("https://github.com/xd4v/oyez/releases/download/v{version}/oyez.dmg");
        Release { dmg: Some(core::Dmg { url, sha256 }), ..release(version) }
    }

    #[test]
    fn update_goes_through_homebrew_when_it_is_there_and_else_oyez_puts_the_release_in_place() {
        let brew = "/opt/homebrew/bin/brew";
        let upgrade = how(Installed::Homebrew { brew }, &with_dmg("0.4.0"));
        assert_eq!(upgrade, Some(How::Homebrew("/opt/homebrew/bin/brew upgrade --cask oyez".into())));
        let moved = how(Installed::Download { brew: Some(brew) }, &with_dmg("0.4.0"));
        assert!(matches!(moved, Some(How::Homebrew(command)) if command.contains("install --cask --force")));
        let itself = how(Installed::Download { brew: None }, &with_dmg("0.4.0"));
        assert_eq!(itself, Some(How::Itself(with_dmg("0.4.0").dmg.unwrap())));
        assert_eq!(how(Installed::Download { brew: None }, &release("0.4.0")), None, "a feed naming no DMG: its page");
    }

    #[test]
    fn update_before_oyez_knows_how_this_copy_came_opens_the_page() {
        let state = State::default();
        assert_eq!(how_now(&state, &with_dmg("0.4.0")), None, "never itself over a copy Homebrew may keep");
        let known = State { came: Some(Installed::Download { brew: None }), ..State::default() };
        assert!(matches!(how_now(&known, &with_dmg("0.4.0")), Some(How::Itself(_))));
    }

    #[test]
    fn an_update_clicked_twice_runs_once() {
        let mut state = State::default();
        assert!(state.begin_update());
        assert!(!state.begin_update(), "a second click while it runs does nothing");
        state.updating = false;
        assert!(state.begin_update(), "once it ended, again");
    }
}

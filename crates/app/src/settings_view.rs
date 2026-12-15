//! Settings (decisions.md §6 Settings, `mockups/oyez-settings-agents.html`,
//! `oyez-settings-boards`), with the tabs that work: Agents and Boards. Each agent's profile
//! connects with a click: its hooks merged into its own config, backed up first, taken out exactly
//! on disconnect (`docs/plans/connecting-agents.md`). Boards' switches apply at once (`prefs`).

use std::path::PathBuf;
use std::sync::Arc;

use gpui::{
    App, AppContext, Bounds, ClipboardItem, Context, Div, InteractiveElement, IntoElement, ParentElement, Render,
    SharedString, Stateful, StatefulInteractiveElement, Styled, Task, TitlebarOptions, Window, WindowBounds,
    WindowOptions, div, point, prelude::FluentBuilder, px, size,
};
use oyez_core::connect::{self, Found, Harness, Hooked, Profile, listing};
use oyez_core::settings::Boards;
use oyez_core::words::Trouble;

use crate::chrome::Chrome;
use crate::keymap::{Command, Group, ROWS, Refused};
use crate::theme::{colour, layout, space, text};
use gpui::{Entity, FocusHandle, Focusable, KeyDownEvent};
use gpui_base::input::{Input, InputEvent, InputState};
use oyez_core::paths::tilde;

gpui::actions!(settings, [OpenSettings, LookAgain]);

/// The Settings window, while it is open: ⌘, brings it forward rather than opening another.
struct Open(gpui::WindowHandle<Chrome>);

impl gpui::Global for Open {}

/// Opens Settings (⌘,), or brings it forward. Connecting writes hooks that run the `oyez` beside
/// this app.
pub fn open(cx: &mut App) {
    if let Some(handle) = cx.try_global::<Open>().map(|open| open.0)
        && handle.update(cx, |_, window, _| window.activate_window()).is_ok()
    {
        return;
    }
    let home = std::env::home_dir().unwrap_or_else(std::env::temp_dir);
    let shell = std::env::var_os("SHELL").map_or_else(|| PathBuf::from("/bin/zsh"), PathBuf::from);
    let setup = Setup {
        oyez: crate::shell::oyez(),
        backups: oyez_core::settings::support_dir(&home).join("backups"),
        find: Arc::new(move || connect::find_agents(&shell)),
        home,
    };
    let (width, height) = layout::SETTINGS_SIZE;
    let (light_x, light_y) = crate::chrome::traffic_light_position();
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(width), px(height)), cx))),
        titlebar: Some(TitlebarOptions {
            title: Some("Settings".into()),
            appears_transparent: true,
            traffic_light_position: Some(point(px(light_x), px(light_y))),
        }),
        ..Default::default()
    };
    let opened = cx.open_window(options, |window, cx| {
        let view = cx.new(|cx| SettingsView::new(setup, window, cx));
        cx.new(|_| Chrome {
            main: Some(Box::new(move |_, _| view.clone().into_any_element())),
            bare: true,
            title: Some("Settings".into()),
            padded: false,
            ..Chrome::default()
        })
    });
    if let Ok(handle) = opened {
        cx.set_global(Open(handle));
    }
}

/// Whether any agent is connected on this Mac, once checked (`connect::any_connected`): the status
/// bar says `no agents connected` while none is. Unknown until checked, which says nothing.
struct Connected(bool);

impl gpui::Global for Connected {}

/// Whether any agent is connected, if known.
pub fn connected(cx: &App) -> Option<bool> {
    cx.try_global::<Connected>().map(|connected| connected.0)
}

/// What is known now of agents connected.
pub fn know_connected(connected: bool, cx: &mut App) {
    if self::connected(cx) != Some(connected) {
        cx.set_global(Connected(connected));
        cx.refresh_windows();
    }
}

/// At launch, off the UI thread: moves the agents Atelier connected over to the `oyez` beside this
/// app (decisions.md §2), brings those connected before up to date with it (`connect::update`:
/// you connected them, keeping them working asks nothing), then finds out whether any agent is
/// connected. What fails is said in the status bar: an agent left behind reports to nothing.
pub fn keep_agents_connected(cx: &mut App) {
    let Some(home) = std::env::home_dir() else { return };
    let oyez = crate::shell::oyez();
    let backups = oyez_core::settings::support_dir(&home).join("backups");
    let shell = std::env::var_os("SHELL").map_or_else(|| PathBuf::from("/bin/zsh"), PathBuf::from);
    let keeping = cx.background_executor().spawn(async move {
        let left = connect::profiles(&home).iter().any(Profile::atelier_left);
        // Hooks never point at nothing.
        if !oyez.is_file() {
            let why = left.then(|| {
                Trouble::new(oyez_core::say!(
                    "Your agents still report to Atelier: this oyez has no command line beside it to move them to. \
                     Install oyez again."
                ))
            });
            return (why, connect::any_connected(&home, &oyez));
        }
        let outdated = connect::outdated(&home, &oyez);
        // Claude Code's server goes through its own `claude`, found where your shell finds it:
        // a login shell, started only when one of its profiles needs it.
        let claude = (left || outdated.iter().any(|profile| profile.harness == Harness::Claude)).then(|| {
            let path = connect::login_path(&shell);
            connect::find_in_path(&path, Harness::Claude.name(), |program| program.is_file())
        });
        let claude = claude.flatten();
        let moved = match left {
            true => connect::migrate(&home, &oyez, &backups, claude.as_deref()).err(),
            false => None,
        };
        // One the move just connected is connected again as once: nothing written twice.
        let updated = connect::update(&outdated, &oyez, &backups, claude.as_deref()).err();
        let why = match (moved, updated) {
            (Some(why), _) => Some(
                Trouble::new(oyez_core::say!("Your agents still report to Atelier: they could not be moved over."))
                    .printed(why),
            ),
            (None, Some(why)) => Some(
                Trouble::new(oyez_core::say!(
                    "Your agents may not report to oyez: they could not be brought up to date."
                ))
                .printed(why),
            ),
            (None, None) => None,
        };
        (why, connect::any_connected(&home, &oyez))
    });
    cx.spawn(async move |cx| {
        let (why, connected) = keeping.await;
        cx.update(|cx| {
            if let Some(why) = why {
                let then = crate::vaults::Then { label: "open Settings", action: Box::new(OpenSettings) };
                crate::vaults::say(why, Some(then), cx);
            }
            know_connected(connected, cx);
        });
    })
    .detach();
}

/// Where connecting reads and writes: your home folder (its agents' config folders), oyez's
/// `oyez` (what the hooks run), and where backups are kept.
#[derive(Clone)]
pub struct Setup {
    pub home: PathBuf,
    pub oyez: PathBuf,
    pub backups: PathBuf,
    /// Finds the agents on this Mac (`connect::find_agents` with your shell); off the UI thread.
    pub find: Arc<dyn Fn() -> Vec<Found> + Send + Sync>,
}

/// One profile's row: how it stands, and whether a connect or disconnect is under way.
#[derive(Clone, Debug)]
pub struct Row {
    pub profile: Profile,
    pub state: Result<Hooked, String>,
    /// What went wrong the last time it was connected or disconnected, until it is tried again.
    pub error: Option<String>,
    pub busy: bool,
    /// What connecting added, listed on asking ("show details").
    pub hooks_shown: bool,
}

pub struct SettingsView {
    setup: Setup,
    /// The agents found, once looked for.
    found: Option<Vec<Found>>,
    rows: Vec<Row>,
    /// Whether oyez's `oyez` is there: hooks that would run nothing are never written.
    oyez_found: bool,
    /// Whether any other agent's way in is shown ("how").
    how_shown: bool,
    _loading: Option<Task<()>>,
    page: Page,
    _prefs: gpui::Subscription,
    _activation: gpui::Subscription,
    /// Settings › Shortcuts: its search field, the row taking keys, why the last keys were not
    /// taken, and the keyboard while a row takes keys.
    search: Entity<InputState>,
    recording: Option<Command>,
    refused: Option<String>,
    focus: FocusHandle,
    _search: gpui::Subscription,
}

/// A tab of Settings, of those that work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    General,
    Agents,
    Boards,
    Shortcuts,
}

impl Page {
    const ALL: [Page; 4] = [Page::General, Page::Agents, Page::Boards, Page::Shortcuts];

    fn title(self) -> &'static str {
        match self {
            Page::General => "General",
            Page::Agents => "Agents",
            Page::Boards => "Boards",
            Page::Shortcuts => "Shortcuts",
        }
    }
}

impl SettingsView {
    pub fn new(setup: Setup, window: &mut Window, cx: &mut Context<Self>) -> SettingsView {
        let search = cx.new(|cx| crate::form::input(InputState::new(window, cx).placeholder("Search shortcuts")));
        let searched = cx.subscribe(&search, |_, _, _: &InputEvent, cx| cx.notify());
        let mut view = SettingsView {
            search,
            recording: None,
            refused: None,
            focus: cx.focus_handle(),
            _search: searched,
            setup,
            found: None,
            rows: Vec::new(),
            oyez_found: true,
            how_shown: false,
            _loading: None,
            page: Page::Agents,
            _prefs: crate::prefs::observe(cx),
            // Back to the front with no agent found: looked for again (one installed meanwhile).
            _activation: cx.observe_window_activation(window, |view, window, cx| {
                if window.is_window_active() && view.none_found() {
                    view.load(cx);
                }
            }),
        };
        view.load(cx);
        view
    }

    /// The rows, for tests.
    #[cfg(test)]
    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// Finds the agents and their profiles, and how each stands: your shell, the agents and their
    /// files, all off the UI thread.
    fn load(&mut self, cx: &mut Context<Self>) {
        let setup = self.setup.clone();
        let loading = cx.background_executor().spawn(async move {
            let found = (setup.find)();
            // Each config folder, and an agent found with none yet: its default, made on connect.
            let rows = connect::offered(&setup.home, &found)
                .into_iter()
                .map(|profile| Row {
                    state: profile.linked(&setup.oyez),
                    profile,
                    error: None,
                    busy: false,
                    hooks_shown: false,
                })
                .collect();
            (found, rows, setup.oyez.is_file())
        });
        self._loading = Some(cx.spawn(async move |this, cx| {
            let (found, rows, oyez_found) = loading.await;
            let _ = this.update(cx, |view, cx| {
                view.found = Some(found);
                view.rows = rows;
                view.oyez_found = oyez_found;
                cx.notify();
            });
        }));
    }

    /// Connects a row's profile, off the UI thread.
    pub fn connect(&mut self, index: usize, cx: &mut Context<Self>) {
        self.change(index, true, cx);
    }

    /// Disconnects a row's profile, off the UI thread.
    pub fn disconnect(&mut self, index: usize, cx: &mut Context<Self>) {
        self.change(index, false, cx);
    }

    fn change(&mut self, index: usize, connect: bool, cx: &mut Context<Self>) {
        let Some(row) = self.rows.get_mut(index).filter(|row| !row.busy) else { return };
        row.busy = true;
        cx.notify();
        let (profile, oyez, backups) = (row.profile.clone(), self.setup.oyez.clone(), self.setup.backups.clone());
        // The agent's own program, for what it adds itself (Claude Code's `claude mcp`).
        let program = self.found.iter().flatten().find(|agent| agent.harness == profile.harness);
        let program = program.and_then(|agent| agent.program.clone());
        let changing = cx.background_executor().spawn(async move {
            let done = match connect {
                true => profile.link(&oyez, &backups, program.as_deref()),
                false => profile.unlink(&backups, program.as_deref()),
            };
            // How it stands now, read again: part of it may be done even when the rest failed.
            (profile.linked(&oyez), done.err())
        });
        cx.spawn(async move |this, cx| {
            let (state, error) = changing.await;
            let _ = this.update(cx, |view, cx| {
                if let Some(row) = view.rows.get_mut(index) {
                    (row.state, row.error, row.busy) = (state, error, false);
                }
                // Connected or not, the status bar says so from now.
                let any = view.rows.iter().any(|row| matches!(row.state, Ok(Hooked::Yes | Hooked::Stale)));
                know_connected(any, cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// An agent: its name once, its profiles under it, each a line of the page's grid; one with
    /// none, not found, with where to read how to install it.
    fn agent(&self, agent: &listing::Agent, window: &Window, cx: &mut Context<Self>) -> Div {
        let harness = agent.harness;
        let lines: Vec<Div> = match agent.rows.is_empty() {
            true => {
                let url = harness.docs();
                let docs = link(SharedString::from(format!("agent-docs-{}", harness.name())))
                    .on_click(move |_, _, cx| cx.open_url(url))
                    .child(url.trim_start_matches("https://"));
                let said = div()
                    .debug_selector(move || format!("agent-{}-not-found", harness.name()))
                    .flex()
                    .text_size(px(text::META))
                    .text_color(colour::TEXT_SECONDARY)
                    .child(format!("{} \u{b7}\u{a0}", listing::NOT_FOUND))
                    .child(docs);
                let [name, ..] = layout::AGENT_CELLS;
                vec![grid().child(cell(name).child(harness.title())).child(cell(layout::AGENT_UNDER).child(said))]
            }
            false => {
                let rows = agent.rows.iter().enumerate();
                rows.flat_map(|(nth, index)| self.profile(*index, nth == 0, window, cx)).collect()
            }
        };
        div()
            .debug_selector(move || format!("agent-{}", harness.name()))
            .py(px(layout::AGENT_GROUP_PAD))
            .border_b(px(layout::HAIRLINE))
            .border_color(colour::HAIRLINE)
            .children(lines)
    }

    /// A profile's line, its agent's name on the first (`first`): its name, its folder, its
    /// details once connected, its switch; under it, what it wrote on asking, and what is wrong.
    fn profile(&self, index: usize, first: bool, window: &Window, cx: &mut Context<Self>) -> Vec<Div> {
        let Some(row) = self.rows.get(index) else { return Vec::new() };
        let harness = row.profile.harness;
        let shown = listing::shown(&row.state, row.error.as_deref(), row.busy, self.oyez_found);
        let home = Some(self.setup.home.as_path());
        let [name, profile, folder, more, toggle] = layout::AGENT_CELLS;
        let details = shown.details.then(|| {
            link(("agent-show-hooks", index))
                .debug_selector(move || format!("agent-show-hooks-{index}"))
                .text_size(px(text::META))
                .on_click(cx.listener(move |view, _, _, cx| {
                    if let Some(row) = view.rows.get_mut(index) {
                        row.hooks_shown = !row.hooks_shown;
                        cx.notify();
                    }
                }))
                .child(if row.hooks_shown { "hide details" } else { "show details" })
        });
        let on = shown.on;
        let switch = switch(on)
            .id(("agent-switch", index))
            .debug_selector(move || format!("agent-switch-{index}"))
            .when(!shown.enabled, |switch| switch.opacity(layout::SWITCH_DIMMED_STRENGTH))
            .when(shown.enabled, |switch| {
                switch.cursor_pointer().on_click(cx.listener(move |view, _, _, cx| match on {
                    true => view.disconnect(index, cx),
                    false => view.connect(index, cx),
                }))
            });
        let line = grid()
            .child(cell(name).when(first, |cell| cell.child(harness.title())))
            .child(cell(profile).child(div().min_w_0().truncate().child(listing::name(&row.profile))))
            .child(
                cell(folder).child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_size(px(text::META))
                        .text_color(colour::TEXT_SECONDARY)
                        .child(tilde(&row.profile.folder, home)),
                ),
            )
            .child(cell(more).justify_end().children(details))
            .child(cell(toggle).justify_end().child(switch));
        // What connecting wrote, each file named from its profile's folder, else in full
        // (Claude's `~/.claude.json`).
        let hooks = (shown.details && row.hooks_shown).then(|| {
            let files: Vec<String> = row
                .profile
                .files()
                .iter()
                .map(|file| match file.strip_prefix(&row.profile.folder) {
                    Ok(inside) => inside.display().to_string(),
                    Err(_) => tilde(file, home),
                })
                .collect();
            let mut notes = vec![format!("writes {}", files.join(" and "))];
            if harness == Harness::Codex {
                notes.push(oyez_core::say!("Codex asks once to trust these hooks, the next time it starts."));
            }
            let (above, below) = layout::HOOKS_SHOWN_PAD;
            let notes =
                notes.into_iter().map(|note| div().pt(px(space::S4)).text_color(colour::TEXT_SECONDARY).child(note));
            grid().child(
                under()
                    .pt(px(above))
                    .pb(px(below))
                    .debug_selector(move || format!("agent-hooks-{index}"))
                    .child(hook_lines(connect::described(harness)).children(notes)),
            )
        });
        let failed = shown.failed.map(|why| {
            // Its words, and what Claude Code printed behind copy output.
            let trouble = Trouble::read(&why);
            let words = crate::trouble::element(
                &trouble,
                format!("agent-error-{index}-said"),
                cx.entity_id(),
                Vec::new(),
                window,
                cx,
            );
            let said = meta_of(words, colour::FAILED).debug_selector(move || format!("agent-error-{index}"));
            grid().child(under().pb(px(layout::AGENT_NOTE_PAD)).child(said))
        });
        [Some(line), hooks, failed].into_iter().flatten().collect()
    }

    /// Any other agent: one quiet line, opening the commands its own hooks call, to copy.
    fn other(&self, cx: &mut Context<Self>) -> Div {
        let how = link("agents-how")
            .debug_selector(|| "agents-how".into())
            .on_click(cx.listener(|view, _, _, cx| {
                view.how_shown = !view.how_shown;
                cx.notify();
            }))
            .child(if self.how_shown { "hide" } else { "how" });
        let line = div()
            .pt(px(layout::AGENTS_OTHER_TOP))
            .min_h(px(layout::AGENT_LINE))
            .flex()
            .items_center()
            .text_size(px(text::META))
            .text_color(colour::TEXT_SECONDARY)
            .child("Another agent? Any CLI agent can report its state \u{b7}\u{a0}")
            .child(how);
        let commands = self.how_shown.then(|| {
            let oyez = self.setup.oyez.to_string_lossy().into_owned();
            let copied = REPORTS.map(|(_, word)| format!("{oyez} status {word}")).join("\n");
            let copy = link("agent-copy")
                .debug_selector(|| "agent-copy".into())
                .pt(px(space::S4))
                .on_click(
                    cx.listener(move |_, _, _, cx| cx.write_to_clipboard(ClipboardItem::new_string(copied.clone()))),
                )
                .child("copy");
            let lines: Vec<(String, String)> = REPORTS
                .iter()
                .map(|(said, word)| (said.to_string(), format!("oyez status {word}")))
                .chain([("to come back".into(), "--session <id> --resume '<command with {session}>'".into())])
                .collect();
            let (above, below) = layout::HOOKS_SHOWN_PAD;
            let note = meta(
                "Call these from its own hooks. TASK_ID is already set in every pane.".into(),
                colour::TEXT_SECONDARY,
            )
            .pb(px(space::S4));
            div().pt(px(above)).pb(px(below)).child(note).child(hook_lines(lines).child(copy))
        });
        div().flex().flex_col().child(line).children(commands)
    }
}

fn meta(words: String, colour: gpui::Rgba) -> Div {
    meta_of(SharedString::from(words), colour)
}

/// `meta`, of an element.
fn meta_of(said: impl IntoElement, colour: gpui::Rgba) -> Div {
    div().text_size(px(text::META)).text_color(colour).child(said)
}

impl SettingsView {
    /// Whether looking found no agent on this Mac and no profile of one (`oyez-agents-none`).
    fn none_found(&self) -> bool {
        let none = |found: &Vec<Found>| found.iter().all(|agent| agent.program.is_none());
        self.found.as_ref().is_some_and(none) && self.rows.is_empty()
    }

    /// No agent found: where to read how to install each, never a command to paste; Look again;
    /// and any CLI agent's way in.
    fn none_found_page(&self, cx: &mut Context<Self>) -> Vec<Div> {
        let docs = Harness::ALL.map(|harness| {
            let url = harness.docs();
            let selector = format!("agent-docs-{}", harness.name());
            columns_two(
                div().child(harness.title()).into_any_element(),
                link(SharedString::from(selector.clone()))
                    .debug_selector(move || selector)
                    .text_size(px(text::META))
                    .on_click(move |_, _, cx| cx.open_url(url))
                    .child(url.trim_start_matches("https://"))
                    .into_any_element(),
            )
        });
        let look = div()
            .mt(px(layout::AGENTS_NONE_ACTIONS_TOP))
            .flex()
            .items_center()
            .gap(px(layout::AGENTS_NONE_ACTIONS_GAP))
            .child(
                crate::form::solid_button(
                    "agents-look-again",
                    "Look again",
                    Some(crate::keymap::shown(crate::keymap::Command::LookAgain)),
                )
                .on_click(cx.listener(|view, _, _, cx| view.load(cx))),
            )
            .child(meta("oyez also looks each time this window comes back.".into(), colour::TEXT_SECONDARY));
        let found = div()
            .debug_selector(|| "agents-none-found".into())
            .flex()
            .flex_col()
            .child(heading("agents"))
            .child(div().pt(px(layout::AGENTS_NONE_PAD_TOP)).child("No agent found on this Mac"))
            .child(
                div()
                    .mt(px(layout::AGENTS_NONE_TEXT_GAP.0))
                    .mb(px(layout::AGENTS_NONE_TEXT_GAP.1))
                    .text_size(px(text::META))
                    .text_color(colour::TEXT_SECONDARY)
                    .child("oyez looked for claude, pi and codex on your PATH. Install one as its docs say, then look again."),
            )
            .children(docs)
            .child(look);
        let other = div().flex().flex_col().child(heading("another agent")).child(
            meta(
                "Any CLI agent works. Call oyez status working, waiting or done from its hooks.".into(),
                colour::TEXT_SECONDARY,
            )
            .mt(px(layout::AGENTS_NONE_OTHER_TOP)),
        );
        vec![found, other]
    }
}

/// A row of two columns, as the mockup's grid shares them (`span 3 / span 9`).
fn columns_two(name: gpui::AnyElement, value: gpui::AnyElement) -> Div {
    div()
        .py(px(layout::AGENTS_NONE_ROW_PAD))
        .flex()
        .items_center()
        .gap(px(layout::AGENT_COLUMN_GAP))
        .child(div().flex_basis(gpui::relative(3.0 / 12.0)).flex_shrink_0().child(name))
        .child(div().flex_1().min_w_0().child(value))
}

/// The words any other agent's hooks report, as the page says each, and as `oyez status` takes it.
const REPORTS: [(&str, &str); 3] = [("working", "working"), ("waiting on you", "waiting"), ("done", "done")];

/// A link: blue where you can act, lighter under the pointer.
fn link(id: impl Into<gpui::ElementId>) -> Stateful<Div> {
    div().id(id).cursor_pointer().text_color(colour::YOU).hover(|style| style.text_color(colour::YOU_HOVER))
}

/// Settings › Agents' grid: twelve columns, as the mockup's (`repeat(12, 1fr)`).
fn grid() -> Div {
    div().grid().grid_cols(layout::AGENTS_GRID).gap_x(px(layout::AGENT_COLUMN_GAP))
}

/// A cell of the grid, from line to line, a line's height, its content centred down it.
fn cell((from, to): (i16, i16)) -> Div {
    div().col_start(from).col_end(to).min_w_0().min_h(px(layout::AGENT_LINE)).flex().items_center()
}

/// What sits under a profile's line: from its profile's column on.
fn under() -> Div {
    let (from, to) = layout::AGENT_UNDER;
    div().col_start(from).col_end(to).min_w_0()
}

/// Each event, and what it runs, a line each.
fn hook_lines(lines: Vec<(String, String)>) -> Div {
    let lines = lines.into_iter().map(|(event, command)| {
        div()
            .flex()
            .gap(px(space::S16))
            .child(
                div()
                    .flex_none()
                    .w(px(layout::HOOK_EVENT_WIDTH))
                    .whitespace_nowrap()
                    .text_color(colour::TEXT_SECONDARY)
                    .child(event),
            )
            .child(command)
    });
    div().flex().flex_col().gap(px(layout::HOOK_LINE_GAP)).text_size(px(text::META)).children(lines)
}

/// A switch of Settings › Boards: what it says, and the setting it shows and flips.
struct Switch {
    id: &'static str,
    title: &'static str,
    note: Option<&'static str>,
    on: fn(&Boards) -> bool,
    flip: fn(&mut Boards),
}

/// Settings › Boards, section by section (`oyez-settings-boards`).
const BOARDS: [(&str, &[Switch]); 2] = [
    (
        "status changes",
        &[
            Switch {
                id: "confirm-hooks",
                title: "Confirm before hooks run",
                note: Some(
                    "Lists the hooks a move will run and asks first. Off: they just run. A failing hook still stops \
                     the move.",
                ),
                on: |boards| boards.confirm_hooks,
                flip: |boards| boards.confirm_hooks = !boards.confirm_hooks,
            },
            Switch {
                id: "open-layout",
                title: "Open the column\u{2019}s layout when a task arrives",
                note: Some(
                    "Review opens the task file and the diff side by side. Set per column from its \u{b7}\u{b7}\u{b7} menu.",
                ),
                on: |boards| boards.open_layout,
                flip: |boards| boards.open_layout = !boards.open_layout,
            },
        ],
    ),
    (
        "diff",
        &[
            Switch {
                id: "since-you-looked",
                title: "Open on what changed since you looked",
                note: Some("Off: on the whole branch. The diff\u{2019}s header switches between them either way."),
                on: |boards| boards.since_you_looked,
                flip: |boards| boards.since_you_looked = !boards.since_you_looked,
            },
            Switch {
                id: "fold-tests",
                title: "Fold tests",
                note: None,
                on: |boards| boards.fold_tests,
                flip: |boards| boards.fold_tests = !boards.fold_tests,
            },
            Switch {
                id: "fold-generated",
                title: "Fold generated files and lockfiles",
                note: None,
                on: |boards| boards.fold_generated,
                flip: |boards| boards.fold_generated = !boards.fold_generated,
            },
        ],
    ),
];

/// A section's heading, over a hairline.
fn heading(words: &'static str) -> Div {
    div()
        .pb(px(layout::FIELD_LABEL_GAP))
        .border_b(px(layout::HAIRLINE))
        .border_color(colour::HAIRLINE)
        .text_size(px(text::META))
        .text_color(colour::TEXT_SECONDARY)
        .child(words)
}

/// A switch, on or off (`oyez-settings-boards`).
fn switch(on: bool) -> Div {
    let (width, height) = layout::SWITCH;
    let knob = div()
        .absolute()
        .top(px(layout::SWITCH_INSET))
        .left(px(if on { width - layout::SWITCH_KNOB - layout::SWITCH_INSET } else { layout::SWITCH_INSET }))
        .size(px(layout::SWITCH_KNOB))
        .rounded_full()
        .bg(if on { colour::ON_YOU } else { colour::TEXT_SECONDARY });
    div()
        .flex_none()
        .relative()
        .w(px(width))
        .h(px(height))
        .rounded_full()
        .bg(if on { colour::YOU } else { colour::BORDER })
        .child(knob)
}

/// A setting: its title and its control on one line, what it does below in a quiet tone. A click
/// anywhere on the line works the control.
fn setting(id: &'static str, title: &'static str, note: Option<&'static str>, control: Div) -> Stateful<Div> {
    setting_with(id, title, note.map(|note| note.into_any_element()), control)
}

/// `setting`, its note any text: one with a command in it shows the command as one.
fn setting_with(id: &'static str, title: &'static str, note: Option<gpui::AnyElement>, control: Div) -> Stateful<Div> {
    let line = div()
        .flex()
        .items_center()
        .gap(px(layout::SETTING_LINE_GAP))
        .min_h(px(layout::SETTING_LINE))
        .child(title)
        .child(div().ml_auto().child(control));
    let note = note.map(|note| {
        div()
            .max_w(px(layout::SETTING_NOTE_MEASURE))
            .text_size(px(text::META))
            .text_color(colour::TEXT_SECONDARY)
            .child(note)
    });
    div()
        .id(id)
        .debug_selector(move || format!("setting-{id}"))
        .cursor_pointer()
        .py(px(layout::SETTING_PAD))
        .flex()
        .flex_col()
        .gap(px(layout::SETTING_NOTE_GAP))
        .child(line)
        .children(note)
}

impl SettingsView {
    /// Settings › Shortcuts (`oyez-settings-shortcuts`): every command run by name with its keys,
    /// as §6 groups them, found by name; a click takes the next keys pressed.
    fn shortcuts_page(&self, cx: &mut Context<Self>) -> Div {
        let query = self.search.read(cx).value().trim().to_lowercase();
        let shown = |row: &&crate::keymap::Row| query.is_empty() || row.label.to_lowercase().contains(&query);
        let mut groups: Vec<Option<Div>> = Vec::new();
        for group in Group::ALL {
            let rows: Vec<Stateful<Div>> =
                ROWS.iter().filter(|row| row.group == group).filter(shown).map(|row| self.shortcut(row, cx)).collect();
            groups.push((!rows.is_empty()).then(|| {
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(heading(group.title()))
                    .child(div().pt(px(layout::SHORTCUT_ROWS_TOP)).flex().flex_col().children(rows))
            }));
        }
        // Two by two, as the mockup's grid (navigate and tasks, then panes and window): a row of
        // groups as tall as its taller.
        let (gap_y, gap_x) = layout::SHORTCUTS_GAP;
        let mut groups = groups.into_iter();
        let pairs: Vec<Div> = std::iter::from_fn(|| Some((groups.next()?, groups.next()?)))
            .filter_map(|(left, right)| {
                (left.is_some() || right.is_some()).then(|| {
                    let slot = |group: Option<Div>| group.unwrap_or_else(|| div().flex_1());
                    div().flex().items_start().gap(px(gap_x)).child(slot(left)).child(slot(right))
                })
            })
            .collect();
        let nothing = pairs.is_empty().then(|| meta("nothing matches".into(), colour::TEXT_SECONDARY));
        let (pad_y, pad_x) = layout::SHORTCUTS_FIELD_PAD;
        let field = div()
            .h(px(layout::SHORTCUTS_FIELD_HEIGHT))
            .py(px(pad_y))
            .px(px(pad_x))
            .flex()
            .items_center()
            .gap(px(layout::SHORTCUTS_FIELD_GAP))
            .border(px(layout::HAIRLINE))
            .border_color(colour::BORDER)
            .rounded(px(layout::RADIUS))
            .child(div().text_color(colour::TEXT_SECONDARY).child("\u{203A}"))
            .child(div().flex_1().child(Input::new(&self.search)));
        let said = match &self.refused {
            Some(why) => meta(why.clone(), colour::FAILED).debug_selector(|| "shortcuts-refused".into()),
            None => div().child("Click a shortcut to change it."),
        };
        let reset = (!crate::keymap::chosen().is_empty()).then(|| {
            div()
                .id("shortcuts-reset")
                .debug_selector(|| "shortcuts-reset".into())
                .ml_auto()
                .cursor_pointer()
                .text_color(colour::YOU)
                .hover(|style| style.text_color(colour::YOU_HOVER))
                .on_click(cx.listener(|view, _, window, cx| {
                    view.stop_recording(window, cx);
                    crate::prefs::set_keys(Vec::new(), cx);
                }))
                .child("Reset all")
        });
        let footer = div()
            .flex()
            .gap(px(space::S16))
            .text_size(px(text::META))
            .text_color(colour::TEXT_SECONDARY)
            .child(said)
            .children(reset);
        // The groups scroll between the field and the footer, which stay.
        let list = div()
            .id("shortcuts-list")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(gap_y))
            .children(pairs)
            .children(nothing);
        div().flex_1().min_h_0().flex().flex_col().gap(px(gap_y)).child(field).child(list).child(footer)
    }

    /// A row: its name, and its keys as chips; while it takes keys, `press keys` and `cancel`. A
    /// numbered family's keys stay as they are.
    fn shortcut(&self, row: &crate::keymap::Row, cx: &mut Context<Self>) -> Stateful<Div> {
        let command = row.command();
        let recording = command.is_some() && command == self.recording;
        let name = command.map_or_else(|| row.label.to_string(), |command| format!("{command:?}"));
        let right = match recording {
            true => div()
                .flex()
                .gap(px(space::S16))
                .text_size(px(text::META))
                .child(
                    div().debug_selector(|| "shortcut-press-keys".into()).text_color(colour::YOU).child("press keys"),
                )
                .child(
                    div()
                        .id("shortcut-cancel")
                        .cursor_pointer()
                        .text_color(colour::TEXT_SECONDARY)
                        .on_click(cx.listener(|view, _, window, cx| view.stop_recording(window, cx)))
                        .child("cancel"),
                ),
            false => {
                let selector = format!("shortcut-keys-{name}");
                div().debug_selector(move || selector).flex().gap(px(layout::KEY_CHIP_GAP)).children(
                    chips(row).into_iter().map(|chip| {
                        crate::chrome::key_chip(chip, layout::KEY_CHIP_HEIGHT, layout::KEY_CHIP_PAD_X)
                            .min_w(px(layout::KEY_CHIP_MIN))
                    }),
                )
            }
        };
        let selector = format!("shortcut-{name}");
        div()
            .id(SharedString::from(selector.clone()))
            .debug_selector(move || selector)
            .flex()
            .items_center()
            .min_h(px(layout::SHORTCUT_ROW_HEIGHT))
            .px(px(layout::SHORTCUT_ROW_PAD))
            .mx(px(-layout::SHORTCUT_ROW_PAD))
            .rounded(px(layout::RADIUS))
            .when(recording, |row| row.bg(colour::SELECTED))
            .when_some(command, |row, command| {
                row.cursor_pointer().on_click(cx.listener(move |view, _, window, cx| view.record(command, window, cx)))
            })
            .child(row.label)
            .child(div().ml_auto().child(right))
    }

    /// The row of `command` takes the next keys pressed: the keyboard is the page's until it has.
    fn record(&mut self, command: Command, window: &mut Window, cx: &mut Context<Self>) {
        if self.recording == Some(command) {
            return;
        }
        self.recording = Some(command);
        self.refused = None;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// No row takes keys: the keyboard back to the search field.
    fn stop_recording(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.recording = None;
        self.refused = None;
        window.focus(&self.search.focus_handle(cx), cx);
        cx.notify();
    }

    /// Keys pressed while a row takes them: taken, said as refused, or Escape letting it be.
    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(command) = self.recording else { return };
        cx.stop_propagation();
        let keystroke = &event.keystroke;
        if keystroke.key == "escape" && keystroke.modifiers.number_of_modifiers() == 0 {
            return self.stop_recording(window, cx);
        }
        match crate::keymap::take(&crate::keymap::table(), command, keystroke) {
            Ok(keys) => {
                let chosen = crate::keymap::chose(&crate::keymap::chosen(), command, &keys);
                crate::prefs::set_keys(chosen, cx);
                self.stop_recording(window, cx);
            }
            Err(why) => {
                self.refused = Some(refused_words(why, keystroke));
                cx.notify();
            }
        }
    }
}

/// Why keys were not taken, as the page says it.
fn refused_words(why: Refused, keystroke: &gpui::Keystroke) -> String {
    match why {
        Refused::Bare => oyez_core::say!("A shortcut needs \u{2318}, \u{2303} or \u{2325}: that key would be typed."),
        Refused::Taken(other) => {
            let name = ROWS
                .iter()
                .find(|row| row.commands.contains(&other))
                .map(|row| row.label.to_string())
                .or_else(|| other.title().map(String::from))
                .unwrap_or_else(|| format!("{other:?}"));
            let keys = keystroke.unparse(gpui::OperatingSystem::Mac);
            let shown = crate::keymap::shown_keys(&keys);
            oyez_core::say!("{shown} is {name}\u{2019}s already.")
        }
    }
}

/// A row's keys as chips, a modifier each then the key (`⌘` `D`); a numbered family's key as its
/// range (`⌘` `1–9`).
fn chips(row: &crate::keymap::Row) -> Vec<String> {
    let Some(first) = row.commands.first() else { return Vec::new() };
    let shown = crate::keymap::shown(*first);
    let modifiers: Vec<String> = shown
        .chars()
        .take_while(|glyph| "\u{2303}\u{2325}\u{21E7}\u{2318}".contains(*glyph))
        .map(String::from)
        .collect();
    let key: String = shown.chars().skip(modifiers.len()).collect();
    let key = if row.command().is_none() { format!("{key}\u{2013}9") } else { key };
    modifiers.into_iter().chain([key]).collect()
}

impl SettingsView {
    /// Settings › General (`oyez-settings-general`): whether a release checks for updates on its
    /// own, and the version, checked now with a click, with how this copy updates.
    fn general_page(&self, cx: &mut Context<Self>) -> Div {
        let on = crate::prefs::general(cx).check_updates;
        let note = "Once a day, oyez asks oyez.sh for the latest version. Nothing else is sent. Off: only Check for \
                    updates asks.";
        let check = setting("check-updates", "Check for updates automatically", Some(note), switch(on)).on_click(
            cx.listener(|_, _, _, cx| {
                let mut general = crate::prefs::general(cx);
                general.check_updates = !general.check_updates;
                crate::prefs::set_general(general, cx);
            }),
        );
        let version = div()
            .flex()
            .gap(px(space::S8))
            .child(div().text_color(colour::TEXT_SECONDARY).child(crate::updates::running()))
            .child(div().text_color(colour::QUIET).child("\u{b7}"))
            .child(div().text_color(colour::YOU).hover(|link| link.text_color(colour::YOU_HOVER)).child("check now"));
        let how = crate::updates::came(cx).map(|came| {
            let (said, command) = came.how_it_updates();
            let command =
                command.map(|at| (at, gpui::HighlightStyle { color: Some(colour::TEXT.into()), ..Default::default() }));
            gpui::StyledText::new(said).with_highlights(command).into_any_element()
        });
        let version = setting_with("version", "Version", how, version)
            .on_click(cx.listener(|_, _, _, cx| crate::updates::check_now(cx)));
        div().flex().flex_col().child(heading("updates")).child(check).child(version)
    }

    /// Settings › Boards: each switch changes its setting at once, for the next move or agent.
    fn boards_page(&self, cx: &mut Context<Self>) -> Vec<Div> {
        let boards = crate::prefs::boards(cx);
        let mut sections: Vec<Div> = BOARDS
            .iter()
            .map(|(name, switches)| {
                let switches = switches.iter().map(|switch_| {
                    let flip = switch_.flip;
                    setting(switch_.id, switch_.title, switch_.note, switch((switch_.on)(&boards))).on_click(
                        cx.listener(move |_, _, _, cx| {
                            let mut boards = crate::prefs::boards(cx);
                            flip(&mut boards);
                            crate::prefs::set_boards(boards, cx);
                        }),
                    )
                });
                div().flex().flex_col().child(heading(name)).children(switches)
            })
            .collect();
        if let Some(why) = crate::prefs::trouble(cx) {
            sections.push(meta(why, colour::FAILED));
        }
        sections
    }

    /// Whether agents open panes here (David, 9 December 2026): at once in the app, and for each
    /// agent's tools from its next session.
    fn panes_section(&self, cx: &mut Context<Self>) -> Div {
        let on = crate::prefs::agents(cx).open_panes;
        let note = "Agents open a pane beside theirs to run a build, a server or a prompt you type into. Off: they \
                    run commands in their own shell, from their next session.";
        let row = setting("agents-open-panes", "Agents open panes", Some(note), switch(on)).on_click(cx.listener(
            |_, _, _, cx| {
                let mut agents = crate::prefs::agents(cx);
                agents.open_panes = !agents.open_panes;
                crate::prefs::set_agents(agents, cx);
            },
        ));
        let back = crate::prefs::agents(cx).back_at_launch;
        let note = "Each agent in a pane when oyez quit starts again in it, waiting on you. Off: each comes back when \
                    you open its task.";
        let back = setting("agents-back-at-launch", "Bring agents back at launch", Some(note), switch(back)).on_click(
            cx.listener(|_, _, _, cx| {
                let mut agents = crate::prefs::agents(cx);
                agents.back_at_launch = !agents.back_at_launch;
                crate::prefs::set_agents(agents, cx);
            }),
        );
        div().flex().flex_col().child(heading("panes")).child(row).child(back)
    }

    /// Settings › Agents: the welcome's question, what connecting does said once, then each
    /// agent once, its profiles under it, each switched on or off; any other agent last.
    fn agents_page(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let intro = div()
            .pb(px(layout::AGENTS_INTRO_PAD))
            .border_b(px(layout::HAIRLINE))
            .border_color(colour::HAIRLINE)
            .child(listing::QUESTION)
            .child(
                meta(format!("{} {}", listing::CONNECTED_MEANS.join(" "), listing::OFF_MEANS), colour::TEXT_SECONDARY)
                    .debug_selector(|| "agents-connected-means".into()),
            );
        let looking = self.found.is_none().then(|| {
            meta("looking\u{2026}".into(), colour::TEXT_SECONDARY).min_h(px(layout::AGENT_LINE)).flex().items_center()
        });
        let oyez = tilde(&self.setup.oyez, Some(&self.setup.home));
        let missing_oyez = (!self.oyez_found).then(|| {
            let why = oyez_core::say!(
                "This oyez has no command line beside it ({oyez}), so connected agents would report to nothing. \
                 Install oyez again, then connect."
            );
            meta(why, colour::FAILED).pt(px(layout::AGENT_GROUP_PAD)).debug_selector(|| "oyez-missing".into())
        });
        let agents: Vec<Div> = match self.found {
            Some(_) => {
                let harnesses = self.rows.iter().map(|row| row.profile.harness);
                listing::agents(harnesses).iter().map(|agent| self.agent(agent, window, cx)).collect()
            }
            None => Vec::new(),
        };
        div()
            .flex()
            .flex_col()
            .child(intro)
            .children(looking)
            .children(missing_oyez)
            .children(agents)
            .when(self.found.is_some(), |section| section.child(self.other(cx)))
    }
}

impl Render for SettingsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tabs = Page::ALL.map(|page| {
            let selected = page == self.page;
            div()
                .id(page.title())
                .debug_selector(move || format!("settings-page-{}", page.title().to_lowercase()))
                .cursor_pointer()
                .py(px(layout::SIDEBAR_ITEM_PAD.0))
                .px(px(layout::SIDEBAR_ITEM_PAD.1))
                .rounded(px(layout::RADIUS))
                .when(selected, |tab| tab.bg(colour::SELECTED))
                .text_color(if selected { colour::TEXT } else { colour::TEXT_SECONDARY })
                .hover(|tab| tab.text_color(colour::TEXT))
                .on_click(cx.listener(move |view, _, window, cx| {
                    view.page = page;
                    view.recording = None;
                    view.refused = None;
                    // Shortcuts: its search field has the keyboard.
                    if page == Page::Shortcuts {
                        window.focus(&view.search.focus_handle(cx), cx);
                    }
                    cx.notify();
                }))
                .child(page.title())
        });
        let nav = div()
            .flex_none()
            .w(px(layout::SETTINGS_NAV_WIDTH))
            .p(px(space::S16))
            .border_r(px(layout::HAIRLINE))
            .border_color(colour::HAIRLINE)
            .flex()
            .flex_col()
            .children(tabs);
        let sections = match self.page {
            Page::Agents if self.none_found() => {
                let mut sections = self.none_found_page(cx);
                sections.push(self.panes_section(cx));
                sections
            }
            Page::Agents => vec![self.agents_page(window, cx), self.panes_section(cx)],
            Page::General => vec![self.general_page(cx)],
            Page::Boards => self.boards_page(cx),
            Page::Shortcuts => vec![self.shortcuts_page(cx)],
        };
        let (pad_y, pad_x) = layout::SETTINGS_PAD;
        // Shortcuts scrolls its own list, its field and footer staying.
        let main = div()
            .id("settings-main")
            .flex_1()
            .min_w_0()
            .when(self.page != Page::Shortcuts, |main| main.overflow_y_scroll())
            .py(px(pad_y))
            .px(px(pad_x))
            .flex()
            .flex_col()
            .gap(px(layout::SETTINGS_SECTION_GAP))
            .children(sections);
        div()
            .size_full()
            .flex()
            .bg(colour::GROUND)
            .text_color(colour::TEXT)
            .text_size(px(text::BODY))
            // While a shortcut's row takes keys, they come here before anything they would run.
            .track_focus(&self.focus)
            .key_context(crate::keymap::Scope::Settings.context().unwrap_or_default())
            .on_action(cx.listener(|view, _: &LookAgain, _, cx| view.load(cx)))
            .capture_key_down(cx.listener(Self::key_down))
            .child(nav)
            .child(main)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TempDir;
    use gpui::{Entity, TestAppContext, VisualTestContext};

    const YOURS: &str = "{\n  \"model\": \"opus\"\n}\n";

    /// A stand-in for `claude` that keeps a profile's MCP servers in its `.claude.json` as
    /// `claude mcp` does; without `CLAUDE_CONFIG_DIR` it writes nothing, so never your own.
    fn fake_claude(home: &TempDir) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let program = home.0.join("bin/claude");
        home.write(
            "bin/claude",
            r#"#!/bin/sh
[ -n "$CLAUDE_CONFIG_DIR" ] || exit 0
case "$2" in
  add-json) printf '{"mcpServers": {"oyez": %s}}' "$6" > "$CLAUDE_CONFIG_DIR/.claude.json" ;;
  remove) printf '{"mcpServers": {}}' > "$CLAUDE_CONFIG_DIR/.claude.json" ;;
esac
"#,
        );
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        program
    }

    fn setup(home: &TempDir) -> Setup {
        let oyez = home.0.join("oyez.app/Contents/MacOS/oyez");
        std::fs::create_dir_all(oyez.parent().unwrap()).unwrap();
        std::fs::write(&oyez, "").unwrap();
        let claude = fake_claude(home);
        let found = |harness, version: Option<&str>| Found {
            harness,
            program: version.map(|_| claude.clone()),
            version: version.map(String::from),
        };
        let agents = vec![
            found(Harness::Claude, Some("2.1.335")),
            found(Harness::Pi, Some("1.7.0")),
            found(Harness::Codex, None),
        ];
        Setup {
            home: home.0.clone(),
            oyez,
            backups: home.0.join("support/backups"),
            find: Arc::new(move || agents.clone()),
        }
    }

    fn settle(view: &Entity<SettingsView>, cx: &mut VisualTestContext, done: impl Fn(&SettingsView) -> bool) -> bool {
        crate::test_support::until(|| {
            cx.run_until_parked();
            cx.update(|window, cx| window.draw(cx).clear(cx));
            view.read_with(cx, |view, _| done(view))
        })
    }

    fn click(cx: &mut VisualTestContext, selector: &'static str) {
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let bounds = cx.debug_bounds(selector).unwrap_or_else(|| panic!("no {selector}"));
        cx.simulate_click(bounds.center(), gpui::Modifiers::default());
        cx.run_until_parked();
    }

    /// Waits for the settings file to say `confirm_hooks`.
    fn kept(file: &std::path::Path, confirm_hooks: bool, cx: &mut VisualTestContext) -> bool {
        crate::test_support::until(|| {
            cx.run_until_parked();
            let read = oyez_core::settings::load(file).map(|settings| settings.boards.confirm_hooks);
            read.is_ok_and(|read| read == confirm_hooks)
        })
    }

    #[gpui::test]
    fn a_switch_on_the_boards_page_changes_its_setting_at_once_and_keeps_it(cx: &mut TestAppContext) {
        let home = TempDir::new();
        let file = home.0.join("support/settings.json");
        oyez_core::settings::remember(&file, std::path::Path::new("/a/vault"), None).unwrap();
        cx.update(|cx| crate::prefs::know(Default::default(), Some(file.clone()), cx));
        let setup = setup(&home);
        let (_view, cx) = cx.add_window_view(|window, cx| SettingsView::new(setup, window, cx));
        click(cx, "settings-page-boards");
        click(cx, "setting-confirm-hooks");
        assert!(!cx.update(|_, cx| crate::prefs::boards(cx).confirm_hooks), "at once");
        assert!(kept(&file, false, cx), "kept");
        click(cx, "setting-confirm-hooks");
        assert!(kept(&file, true, cx), "and back");
        assert_eq!(oyez_core::settings::load(&file).unwrap().vaults.len(), 1, "the vaults kept too");
    }

    #[gpui::test]
    fn checking_for_updates_is_switched_on_the_general_page_and_kept(cx: &mut TestAppContext) {
        let home = TempDir::new();
        let file = home.0.join("support/settings.json");
        oyez_core::settings::remember(&file, std::path::Path::new("/a/vault"), None).unwrap();
        cx.update(|cx| crate::prefs::know(Default::default(), Some(file.clone()), cx));
        let setup = setup(&home);
        let (_view, cx) = cx.add_window_view(|window, cx| SettingsView::new(setup, window, cx));
        click(cx, "settings-page-general");
        assert!(cx.debug_bounds("setting-version").is_some(), "the version, and how this copy updates");
        assert!(cx.update(|_, cx| crate::prefs::general(cx).check_updates), "on");
        click(cx, "setting-check-updates");
        assert!(!cx.update(|_, cx| crate::prefs::general(cx).check_updates), "at once");
        let kept = crate::test_support::until(|| {
            cx.run_until_parked();
            oyez_core::settings::load(&file).is_ok_and(|settings| !settings.general.check_updates)
        });
        assert!(kept, "kept");
        assert_eq!(oyez_core::settings::load(&file).unwrap().vaults.len(), 1, "the vaults kept too");
    }

    #[gpui::test]
    fn agents_opening_panes_is_switched_on_the_agents_page_and_kept(cx: &mut TestAppContext) {
        let home = TempDir::new();
        let file = home.0.join("support/settings.json");
        oyez_core::settings::remember(&file, std::path::Path::new("/a/vault"), None).unwrap();
        cx.update(|cx| crate::prefs::know(Default::default(), Some(file.clone()), cx));
        let setup = setup(&home);
        let (_view, cx) = cx.add_window_view(|window, cx| SettingsView::new(setup, window, cx));
        click(cx, "settings-page-agents");
        assert!(cx.update(|_, cx| crate::prefs::agents(cx).open_panes), "on, as before");
        click(cx, "setting-agents-open-panes");
        assert!(!cx.update(|_, cx| crate::prefs::agents(cx).open_panes), "at once");
        let kept = crate::test_support::until(|| {
            cx.run_until_parked();
            oyez_core::settings::load(&file).is_ok_and(|settings| !settings.agents.open_panes)
        });
        assert!(kept, "kept for the next agent's oyez mcp");
        assert_eq!(oyez_core::settings::load(&file).unwrap().vaults.len(), 1, "the vaults kept too");
    }

    #[gpui::test]
    fn agents_back_at_launch_is_off_and_kept_when_turned_on(cx: &mut TestAppContext) {
        let home = TempDir::new();
        let file = home.0.join("settings.json");
        oyez_core::settings::remember(&file, std::path::Path::new("/a/vault"), None).unwrap();
        cx.update(|cx| crate::prefs::know(Default::default(), Some(file.clone()), cx));
        let setup = setup(&home);
        let (_view, cx) = cx.add_window_view(|window, cx| SettingsView::new(setup, window, cx));
        click(cx, "settings-page-agents");
        assert!(!cx.update(|_, cx| crate::prefs::agents(cx).back_at_launch), "off");
        click(cx, "setting-agents-back-at-launch");
        let kept = crate::test_support::until(|| {
            cx.run_until_parked();
            oyez_core::settings::load(&file).is_ok_and(|settings| settings.agents.back_at_launch)
        });
        assert!(kept, "kept for the next launch");
    }

    #[gpui::test]
    fn a_shortcut_clicked_takes_the_keys_pressed_or_says_why_not(cx: &mut TestAppContext) {
        use crate::keymap::{self, Command};
        let home = TempDir::new();
        let file = home.0.join("support/settings.json");
        oyez_core::settings::remember(&file, std::path::Path::new("/a/vault"), None).unwrap();
        cx.update(|cx| {
            gpui_base::init(cx);
            keymap::choose(Vec::new());
            keymap::remember_base(cx);
            keymap::apply(crate::command_action, cx);
            crate::prefs::know(Default::default(), Some(file.clone()), cx);
        });
        let setup = setup(&home);
        let (view, cx) = cx.add_window_view(|window, cx| SettingsView::new(setup, window, cx));
        let kept = |cx: &mut VisualTestContext, wanted: &[(&str, &str)]| {
            crate::test_support::until(|| {
                cx.run_until_parked();
                let keys = oyez_core::settings::load(&file).map(|settings| settings.keys).unwrap_or_default();
                let wanted: Vec<(String, String)> =
                    wanted.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
                keys == wanted
            })
        };
        let refused =
            |cx: &mut VisualTestContext| view.read_with(cx, |view, _| view.refused.clone()).unwrap_or_default();
        click(cx, "settings-page-shortcuts");
        assert!(cx.debug_bounds("shortcut-keys-SplitRight").is_some(), "its keys");
        // Clicked, it takes the next keys: never one typed, never another's where both work.
        click(cx, "shortcut-SplitRight");
        assert!(cx.debug_bounds("shortcut-press-keys").is_some());
        cx.simulate_keystrokes("s");
        assert!(refused(cx).contains("\u{2318}, \u{2303} or \u{2325}"), "{}", refused(cx));
        cx.simulate_keystrokes("cmd-k");
        assert!(refused(cx).contains("Clear the pane"), "{}", refused(cx));
        cx.simulate_keystrokes("cmd-p");
        assert!(refused(cx).contains("Go to task or board"), "an app-wide key reaches the row first: {}", refused(cx));
        cx.simulate_keystrokes("cmd-shift-s");
        assert_eq!(keymap::shown(Command::SplitRight), "\u{21E7}\u{2318}S", "at once, wherever it is said");
        assert!(cx.debug_bounds("shortcut-press-keys").is_none() && refused(cx).is_empty());
        assert!(kept(cx, &[("SplitRight", "cmd-shift-s")]), "kept");
        // Escape lets it be.
        click(cx, "shortcut-Quit");
        cx.simulate_keystrokes("escape");
        assert!(cx.debug_bounds("shortcut-press-keys").is_none());
        assert_eq!(keymap::shown(Command::Quit), "\u{2318}Q");
        // Reset all: the defaults again.
        click(cx, "shortcuts-reset");
        assert_eq!(keymap::shown(Command::SplitRight), "\u{2318}D");
        assert!(kept(cx, &[]), "nothing chosen");
        assert!(cx.debug_bounds("shortcuts-reset").is_none(), "nothing to reset");
        // Found by name.
        cx.simulate_input("split");
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert!(cx.debug_bounds("shortcut-SplitRight").is_some() && cx.debug_bounds("shortcut-Quit").is_none());
    }

    #[gpui::test]
    fn with_no_agent_found_it_says_where_to_read_and_looks_again(cx: &mut TestAppContext) {
        use std::sync::atomic::{AtomicUsize, Ordering};
        cx.update(|cx| {
            gpui_base::init(cx);
            let bindings = crate::keymap::key_bindings(crate::command_action, cx);
            cx.bind_keys(bindings);
        });
        let home = TempDir::new();
        let looked = Arc::new(AtomicUsize::new(0));
        let counted = looked.clone();
        let setup = Setup {
            find: Arc::new(move || {
                counted.fetch_add(1, Ordering::SeqCst);
                Harness::ALL.iter().map(|harness| Found { harness: *harness, program: None, version: None }).collect()
            }),
            ..setup(&home)
        };
        let (view, cx) = cx.add_window_view(|window, cx| SettingsView::new(setup, window, cx));
        assert!(settle(&view, cx, |view| view.found.is_some()));
        assert!(cx.debug_bounds("agents-none-found").is_some(), "said");
        for harness in ["claude", "pi", "codex"] {
            let docs = format!("agent-docs-{harness}");
            assert!(cx.debug_bounds(Box::leak(docs.into_boxed_str())).is_some(), "{harness}: where to read");
        }
        let seen = looked.load(Ordering::SeqCst);
        click(cx, "agents-look-again");
        assert!(settle(&view, cx, |_| looked.load(Ordering::SeqCst) == seen + 1), "looked again");
        cx.simulate_keystrokes("cmd-r");
        assert!(settle(&view, cx, |_| looked.load(Ordering::SeqCst) == seen + 2), "⌘R too");
        cx.deactivate_window();
        cx.update(|window, _| window.activate_window());
        assert!(settle(&view, cx, |_| looked.load(Ordering::SeqCst) == seen + 3), "and the window back");
    }

    #[gpui::test]
    fn each_switch_changes_its_own_setting_and_only_it(cx: &mut TestAppContext) {
        let home = TempDir::new();
        cx.update(|cx| crate::prefs::know(Default::default(), None, cx));
        let setup = setup(&home);
        let (_view, cx) = cx.add_window_view(|window, cx| SettingsView::new(setup, window, cx));
        click(cx, "settings-page-boards");
        let off = |change: fn(&mut Boards)| {
            let mut boards = Boards::default();
            change(&mut boards);
            boards
        };
        for (selector, after) in [
            ("setting-confirm-hooks", off(|boards| boards.confirm_hooks = false)),
            ("setting-open-layout", off(|boards| boards.open_layout = false)),
            ("setting-since-you-looked", off(|boards| boards.since_you_looked = false)),
            ("setting-fold-tests", off(|boards| boards.fold_tests = false)),
            ("setting-fold-generated", off(|boards| boards.fold_generated = false)),
        ] {
            cx.update(|_, cx| crate::prefs::know(Default::default(), None, cx));
            click(cx, selector);
            assert_eq!(cx.update(|_, cx| crate::prefs::boards(cx)), after, "{selector}");
        }
    }

    #[gpui::test]
    fn each_profile_is_a_row_that_connects_and_disconnects_exactly(cx: &mut TestAppContext) {
        let home = TempDir::new();
        home.write(".claude/settings.json", YOURS);
        home.write(".claude-personal/settings.json", YOURS);
        std::fs::create_dir_all(home.0.join(".pi/agent")).unwrap();
        let setup = setup(&home);
        let (view, cx) = cx.add_window_view(|window, cx| SettingsView::new(setup, window, cx));
        assert!(settle(&view, cx, |view| view.rows().len() == 3), "work and personal Claude, pi");
        let rows: Vec<(Harness, String)> = view.read_with(cx, |view, _| {
            view.rows()
                .iter()
                .map(|row| {
                    (row.profile.harness, row.profile.folder.file_name().unwrap().to_string_lossy().into_owned())
                })
                .collect()
        });
        assert_eq!(
            rows,
            [
                (Harness::Claude, ".claude".into()),
                (Harness::Claude, ".claude-personal".into()),
                (Harness::Pi, "agent".into())
            ]
        );
        // Each agent once, its profiles under it; one not on this Mac said as not found.
        for agent in ["agent-claude", "agent-pi", "agent-codex"] {
            assert!(cx.debug_bounds(agent).is_some(), "{agent}");
        }
        assert!(cx.debug_bounds("agent-codex-not-found").is_some());
        // What connecting does, said once, over them all.
        assert!(cx.debug_bounds("agents-connected-means").is_some());
        assert!(cx.debug_bounds("agent-show-hooks-1").is_none(), "nothing written, nothing to detail");

        let connect = cx.debug_bounds("agent-switch-1").expect("personal Claude's switch");
        cx.simulate_click(connect.center(), gpui::Modifiers::default());
        assert!(settle(&view, cx, |view| matches!(view.rows()[1].state, Ok(Hooked::Yes))));
        let written = std::fs::read_to_string(home.0.join(".claude-personal/settings.json")).unwrap();
        assert!(written.contains("status working --harness claude"), "{written}");
        assert_eq!(std::fs::read_to_string(home.0.join(".claude/settings.json")).unwrap(), YOURS, "only that one");
        // What it wrote only on asking.
        assert!(cx.debug_bounds("agent-hooks-1").is_none());
        let show = cx.debug_bounds("agent-show-hooks-1").expect("show hooks");
        cx.simulate_click(show.center(), gpui::Modifiers::default());
        assert!(cx.debug_bounds("agent-hooks-1").is_some(), "then it lists what it wrote");
        let hide = cx.debug_bounds("agent-show-hooks-1").expect("hide hooks");
        cx.simulate_click(hide.center(), gpui::Modifiers::default());
        assert!(cx.debug_bounds("agent-hooks-1").is_none());

        let disconnect = cx.debug_bounds("agent-switch-1").expect("its switch, to turn it off");
        cx.simulate_click(disconnect.center(), gpui::Modifiers::default());
        assert!(settle(&view, cx, |view| matches!(view.rows()[1].state, Ok(Hooked::No))));
        assert_eq!(
            std::fs::read_to_string(home.0.join(".claude-personal/settings.json")).unwrap(),
            YOURS,
            "byte for byte"
        );
    }

    #[gpui::test]
    fn another_agent_is_one_line_that_opens_how_it_reports(cx: &mut TestAppContext) {
        let home = TempDir::new();
        home.write(".claude/settings.json", YOURS);
        let setup = setup(&home);
        let (view, cx) = cx.add_window_view(|window, cx| SettingsView::new(setup, window, cx));
        assert!(settle(&view, cx, |view| !view.rows().is_empty()));
        assert!(cx.debug_bounds("agent-copy").is_none(), "one quiet line");
        click(cx, "agents-how");
        assert!(cx.debug_bounds("agent-copy").is_some(), "the commands, to copy");
        click(cx, "agents-how");
        assert!(cx.debug_bounds("agent-copy").is_none());
    }

    #[gpui::test]
    fn hooks_another_oyez_still_runs_read_connected_and_say_nothing(cx: &mut TestAppContext) {
        let home = TempDir::new();
        home.write(".claude-personal/settings.json", YOURS);
        let setup = setup(&home);
        let other = home.0.join("dev.app/Contents/MacOS/oyez");
        std::fs::create_dir_all(other.parent().unwrap()).unwrap();
        std::fs::write(&other, "").unwrap();
        let profile = Profile { harness: Harness::Claude, folder: home.0.join(".claude-personal") };
        profile.link(&other, &setup.backups, Some(&home.0.join("bin/claude"))).unwrap();
        let (view, cx) = cx.add_window_view(|window, cx| SettingsView::new(setup, window, cx));
        assert!(settle(&view, cx, |view| !view.rows().is_empty()));
        assert_eq!(view.read_with(cx, |view, _| view.rows()[0].state.clone()), Ok(Hooked::Stale));
        assert!(cx.debug_bounds("agent-show-hooks-0").is_some(), "connected: its details");
        assert!(cx.debug_bounds("agent-error-0").is_none(), "it works: nothing said under it");
        assert!(cx.debug_bounds("agent-reconnect-0").is_none());
    }

    #[gpui::test]
    fn without_oyez_beside_oyez_nothing_connects_and_it_says_why(cx: &mut TestAppContext) {
        let home = TempDir::new();
        home.write(".claude/settings.json", YOURS);
        let mut setup = setup(&home);
        std::fs::remove_file(&setup.oyez).unwrap();
        setup.oyez = home.0.join("nowhere/oyez");
        let (view, cx) = cx.add_window_view(|window, cx| SettingsView::new(setup, window, cx));
        assert!(settle(&view, cx, |view| !view.rows().is_empty()));
        assert!(cx.debug_bounds("oyez-missing").is_some());
        click(cx, "agent-switch-0");
        assert!(view.read_with(cx, |view, _| !view.rows()[0].busy), "no connect to hooks that would run nothing");
        assert_eq!(std::fs::read_to_string(home.0.join(".claude/settings.json")).unwrap(), YOURS);
    }

    #[gpui::test]
    fn hooks_in_but_tools_not_reads_out_of_date_and_says_why(cx: &mut TestAppContext) {
        let home = TempDir::new();
        home.write(".claude-personal/settings.json", YOURS);
        let mut setup = setup(&home);
        // Claude Code not found where your shell looks: no `claude` to give it its tools.
        setup.find = Arc::new(|| vec![Found { harness: Harness::Claude, program: None, version: None }]);
        let (view, cx) = cx.add_window_view(|window, cx| SettingsView::new(setup, window, cx));
        assert!(settle(&view, cx, |view| !view.rows().is_empty()));
        let connect = cx.debug_bounds("agent-switch-0").expect("its switch");
        cx.simulate_click(connect.center(), gpui::Modifiers::default());
        assert!(settle(&view, cx, |view| !view.rows()[0].busy));
        let row = view.read_with(cx, |view, _| view.rows()[0].clone());
        assert_eq!(row.state, Ok(Hooked::Stale), "its hooks are in");
        assert!(row.error.as_deref().is_some_and(|why| why.contains("Claude Code was not found")), "{row:?}");
        assert!(cx.debug_bounds("agent-error-0").is_some(), "said on the row");
    }

    #[gpui::test]
    fn a_config_that_cannot_be_read_says_why_and_stays(cx: &mut TestAppContext) {
        let home = TempDir::new();
        home.write(".claude/settings.json", "{ broken");
        let setup = setup(&home);
        let (view, cx) = cx.add_window_view(|window, cx| SettingsView::new(setup, window, cx));
        assert!(settle(&view, cx, |view| !view.rows().is_empty()));
        let connect = cx.debug_bounds("agent-switch-0").expect("its switch");
        cx.simulate_click(connect.center(), gpui::Modifiers::default());
        assert!(settle(&view, cx, |view| view.rows()[0].error.is_some()), "said");
        assert_eq!(std::fs::read_to_string(home.0.join(".claude/settings.json")).unwrap(), "{ broken");
        assert!(cx.debug_bounds("agent-error-0").is_some());
    }
}

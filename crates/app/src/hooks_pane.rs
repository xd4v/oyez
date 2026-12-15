//! A column's run of hooks, in a pane of its task (`mockups/oyez-hooks-pane.html`, decisions.md
//! §9): a terminal showing each hook as it runs (its heading, its command, its output as it comes,
//! how it ended; written by `core::hook_run`), and a foot saying where the task is going and what
//! is left. Once a hook failed, the same pane is the failure's: `send to <agent> ⌘L`, `copy` and
//! `retry ⌘↵` at its foot.

use std::time::{Duration, Instant};

use gpui::{
    App, AppContext, ClipboardItem, Context, Entity, EventEmitter, FocusHandle, Focusable, InteractiveElement,
    IntoElement, ParentElement, Render, SharedString, StatefulInteractiveElement, Styled, Task, Window, div, px,
};
use oyez_core::hooks::Watch;

use crate::dot::DotState;
use crate::keymap::{Command, Scope};
use crate::pane;
use crate::terminal_view::TerminalView;
use crate::theme::{colour, layout, text};

gpui::actions!(hooks_pane, [SendOutput]);

/// What the pane asks of others: its space, a message typed to its agent; its workspace, the
/// failed hook run again.
pub enum HooksEvent {
    Send(String),
    Retry,
}

impl EventEmitter<HooksEvent> for HooksPane {}

/// Where the run is.
enum State {
    /// A hook runs, or is about to: its name and since when, once it runs.
    Running { foot: String, hook: Option<(String, Instant)> },
    /// It ended with nothing to do: every hook passed, or the rest were cancelled.
    Ended { foot: String },
    /// A hook failed: what `copy` copies (its name, command and output) and what `send` types to
    /// the agent, and whether it was.
    Failed { foot: String, copy: String, message: String, sent: Sent },
}

/// A failure's output, as sent to the agent (`check-output-sent-once`): once typed, it is not
/// sent again; a send that reached no one is said.
#[derive(Clone, PartialEq)]
enum Sent {
    Not,
    To(SharedString),
    NoOne,
}

pub struct HooksPane {
    /// The column whose hooks these are: its tab says `done hooks`.
    column: SharedString,
    terminal: Entity<TerminalView>,
    state: State,
    /// How long its hooks took, run by run: what `all 6 passed` says.
    took: Duration,
    /// The space's agent, by its tab's name.
    agent: Option<SharedString>,
    in_strip: bool,
    copied: pane::Copied,
    /// Draws the running hook's time again when it next reads differently.
    _tick: Option<Task<()>>,
}

impl HooksPane {
    /// A run of `column`'s hooks, showing `restore` first (what it showed before oyez quit).
    pub fn new(column: &str, restore: Vec<u8>, window: &mut Window, cx: &mut Context<Self>) -> HooksPane {
        let terminal = cx.new(|cx| {
            let mut terminal = TerminalView::fed(restore, window, cx);
            // Its strip, or this pane's header, says what it is: the terminal says nothing.
            terminal.set_in_strip(true, cx);
            terminal
        });
        HooksPane {
            column: column.to_string().into(),
            terminal,
            state: State::Running { foot: String::new(), hook: None },
            took: Duration::ZERO,
            agent: None,
            in_strip: false,
            copied: pane::Copied::default(),
            _tick: None,
        }
    }

    /// Where a hook's output goes as it comes: this pane's terminal, as wide as it is now.
    pub fn watch(&self, cx: &App) -> Option<Watch> {
        let feeder = self.terminal.read(cx).feeder()?;
        let columns = u16::try_from(feeder.columns()).unwrap_or(u16::MAX);
        Some(Watch { columns, out: std::sync::Arc::new(move |bytes: &[u8]| feeder.feed(bytes)) })
    }

    /// Writes a line oyez says (`hook_run`) into its terminal.
    pub fn write(&self, text: &str, cx: &App) {
        if let Some(feeder) = self.terminal.read(cx).feeder() {
            feeder.feed(text.as_bytes());
        }
    }

    /// It runs: `foot` says where the task goes and what is left; `hook`, the one running now.
    pub fn running(&mut self, foot: String, hook: Option<String>, cx: &mut Context<Self>) {
        let hook = hook.map(|hook| (hook, Instant::now()));
        let since = hook.as_ref().map(|(_, since)| *since);
        self.state = State::Running { foot, hook };
        // Drawn again only when its time reads differently (`12s`, `13s`, then `1m`, `2m`).
        self._tick = since.map(|since| {
            cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(oyez_core::date::until_short_changes(since.elapsed())).await;
                    if this.update(cx, |_, cx| cx.notify()).is_err() {
                        return;
                    }
                }
            })
        });
        cx.notify();
    }

    /// A hook ended, after `took`.
    pub fn ran(&mut self, took: Duration) {
        self.took += took;
    }

    /// How long its hooks took, run by run.
    pub fn took(&self) -> Duration {
        self.took
    }

    /// It ended with nothing left to do: `foot` says how.
    pub fn ended(&mut self, foot: String, cx: &mut Context<Self>) {
        self.state = State::Ended { foot };
        self._tick = None;
        cx.notify();
    }

    /// A hook failed: `copy`, its name, command and output; `message`, what its agent is sent.
    pub fn failed(&mut self, foot: String, copy: String, message: String, cx: &mut Context<Self>) {
        self.state = State::Failed { foot, copy, message, sent: Sent::Not };
        self._tick = None;
        cx.notify();
    }

    /// Whether its hooks still run.
    pub fn is_running(&self) -> bool {
        matches!(self.state, State::Running { .. })
    }

    /// All it shows, as bytes to show again (`screen::history`).
    pub fn history(&self, cx: &App) -> Vec<u8> {
        self.terminal.read(cx).history()
    }

    /// A failure's foot, what `copy` gives and what its agent is sent.
    pub fn failure(&self) -> Option<(&str, &str, &str)> {
        match &self.state {
            State::Failed { foot, copy, message, .. } => Some((foot, copy, message)),
            State::Running { .. } | State::Ended { .. } => None,
        }
    }

    /// What it shows, its last `lines` as text (`read_pane` reads it).
    pub fn tail_text(&self, lines: usize, cx: &App) -> String {
        self.terminal.read(cx).tail_text(lines)
    }

    /// What its foot says at its left, and the hook it says is running, for tests.
    #[cfg(test)]
    pub fn foot(&self) -> (String, Option<String>) {
        match &self.state {
            State::Running { foot, hook } => (foot.clone(), hook.as_ref().map(|(hook, _)| hook.clone())),
            State::Ended { foot } | State::Failed { foot, .. } => (foot.clone(), None),
        }
    }

    /// The agent its output goes to, by its tab's name, as the space says.
    pub fn set_agent(&mut self, agent: Option<SharedString>, cx: &mut Context<Self>) {
        if self.agent != agent {
            self.agent = agent;
            cx.notify();
        }
    }

    pub fn set_in_strip(&mut self, in_strip: bool, cx: &mut Context<Self>) {
        if in_strip != self.in_strip {
            self.in_strip = in_strip;
            cx.notify();
        }
    }

    /// Its tab: the column's hooks, after a violet dot while they run, a coral one once one failed.
    pub fn face(&self) -> pane::Face {
        let dot = match self.state {
            State::Running { .. } => Some(DotState::Automating),
            State::Failed { .. } => Some(DotState::Failed),
            State::Ended { .. } => None,
        };
        pane::Face { handle: None, label: format!("{} hooks", self.column).into(), dot, unsaved: false }
    }

    /// What the space says of a send: typed to `agent`, or reaching no one.
    pub fn sent(&mut self, agent: Option<SharedString>, cx: &mut Context<Self>) {
        if let State::Failed { sent, .. } = &mut self.state {
            *sent = agent.map_or(Sent::NoOne, Sent::To);
            cx.notify();
        }
    }

    /// ⌘L: the failure's output to the agent, once.
    fn send(&mut self, cx: &mut Context<Self>) {
        if let State::Failed { message, sent, .. } = &self.state
            && !matches!(sent, Sent::To(_))
        {
            cx.emit(HooksEvent::Send(message.clone()));
        }
    }

    /// `copy`: the hook's name, its command and its output, as one block.
    fn copy(&mut self, cx: &mut Context<Self>) {
        if let State::Failed { copy, .. } = &self.state {
            cx.write_to_clipboard(ClipboardItem::new_string(copy.clone()));
            self.copied.now(|pane: &mut HooksPane| &mut pane.copied, cx);
        }
    }

    /// Its foot's right: the hook running and for how long; a failure's actions.
    fn foot_right(&self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        match &self.state {
            State::Running { hook: Some((hook, since)), .. } => Some(
                div()
                    .flex()
                    .gap(px(layout::HOOKS_LINK_GAP))
                    .child(div().text_color(colour::TEXT).child(hook.clone()))
                    .child(oyez_core::date::short(since.elapsed()))
                    .into_any_element(),
            ),
            State::Running { hook: None, .. } | State::Ended { .. } => None,
            State::Failed { sent, .. } => {
                let send = match (sent, &self.agent) {
                    (Sent::To(agent), _) => div().child(format!("sent to {agent}")).into_any_element(),
                    (_, Some(agent)) => link("hooks-send", format!("send to {agent}"), Some(Command::SendOutput))
                        .on_click(cx.listener(|pane, _, _, cx| pane.send(cx)))
                        .into_any_element(),
                    (_, None) => div().child("no agent in this space").into_any_element(),
                };
                let no_one = (*sent == Sent::NoOne).then(|| {
                    let agent = self.agent.clone().unwrap_or_else(|| "the agent".into());
                    div().text_color(colour::FAILED).child(format!("{agent}'s pane is gone"))
                });
                let copy = match self.copied.element() {
                    Some(copied) => copied.into_any_element(),
                    None => link("hooks-copy", "copy".into(), None)
                        .on_click(cx.listener(|pane, _, _, cx| pane.copy(cx)))
                        .into_any_element(),
                };
                let retry = link("hooks-retry", "retry".into(), Some(Command::RetryMove))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(HooksEvent::Retry)));
                Some(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(layout::HOOKS_FOOT_GAP))
                        .children(no_one)
                        .child(send)
                        .child(copy)
                        .child(retry)
                        .into_any_element(),
                )
            }
        }
    }
}

/// A blue link at the foot, with its keys when it has them.
fn link(id: &'static str, words: String, keys: Option<Command>) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .debug_selector(move || id.into())
        .flex()
        .items_center()
        .gap(px(layout::HOOKS_LINK_GAP))
        .cursor_pointer()
        .text_color(colour::YOU)
        .hover(|link| link.text_color(colour::YOU_HOVER))
        .child(words)
        .children(keys.map(|keys| crate::chrome::key_hint(crate::keymap::shown(keys))))
}

impl Focusable for HooksPane {
    /// Its terminal's: what it shows is scrolled, found in and selected there.
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.terminal.focus_handle(cx)
    }
}

impl Render for HooksPane {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let header = (!self.in_strip).then(|| pane::header().child(pane::name(self.face().label)));
        let foot_left = match &self.state {
            State::Running { foot, .. } | State::Ended { foot } | State::Failed { foot, .. } => foot.clone(),
        };
        let right = self.foot_right(cx);
        let (foot_y, foot_x) = layout::HOOKS_FOOT_PAD;
        let foot = div()
            .debug_selector(|| "hooks-foot".into())
            .flex_none()
            .flex()
            .items_center()
            .gap(px(layout::HOOKS_FOOT_GAP))
            .py(px(foot_y))
            .px(px(foot_x))
            .border_t(px(layout::HAIRLINE))
            .border_color(colour::HAIRLINE)
            .text_size(px(text::META))
            .text_color(colour::TEXT_SECONDARY)
            .whitespace_nowrap()
            .child(div().min_w_0().truncate().child(foot_left))
            .children(right.map(|right| div().ml_auto().flex_none().child(right)));
        div()
            .id("hooks-pane")
            .debug_selector(|| "hooks-pane".into())
            .key_context(Scope::Check.context().unwrap_or_default())
            .on_action(cx.listener(|pane, _: &SendOutput, _, cx| pane.send(cx)))
            .size_full()
            .flex()
            .flex_col()
            .children(header)
            .child(div().flex_1().min_h_0().child(self.terminal.clone()))
            .child(foot)
    }
}

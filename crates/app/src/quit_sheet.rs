//! The dialog ⌘Q opens while something works (`oyez-quit`): what quitting would stop, and the way to
//! keep it working with the window closed. Like a sheet, it holds the window.

use gpui::{
    App, Context, EventEmitter, FocusHandle, Focusable, InteractiveElement, IntoElement, ParentElement, Render,
    SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};
use oyez_core::live::{Kind, Live};

use crate::delete_sheet::ConfirmDelete;
use crate::dot::{DotState, dot};
use crate::form::{self, Cancel};
use crate::keymap::{self, Command, Scope};
use crate::theme::{colour, layout, text};

/// What was chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuitChoice {
    /// The window closes; the agents keep working (⌘Q again, or its solid button).
    Keep,
    /// Every agent and hook stops, and oyez quits (⌘⌫).
    Stop,
    Cancel,
}

impl EventEmitter<QuitChoice> for QuitSheet {}

/// The most rows it names: past them, `and 2 more`, so it fits the window however many work.
const MAX_ROWS: usize = 8;

pub struct QuitSheet {
    sentence: String,
    /// Each agent working and each task's hooks running: who, then where and what (`Claude Code`,
    /// `drag-cards · thinking`), and whether it is hooks (violet) rather than an agent (lime).
    rows: Vec<(String, String, bool)>,
    /// `and 2 more`, past the rows it names.
    more: Option<String>,
    /// `4 waiting`, when any wait on you.
    waiting: Option<String>,
    focus: FocusHandle,
}

impl QuitSheet {
    pub fn new(live: &Live, cx: &mut Context<Self>) -> QuitSheet {
        let counts = live.counts();
        let mut rows: Vec<(String, String, bool)> = live
            .rows()
            .into_iter()
            .filter(|row| row.kind != Kind::Waiting)
            .map(|row| {
                let (who, what) = row.sheet_words();
                (who, what, row.kind == Kind::Hooks)
            })
            .collect();
        let past = rows.len().saturating_sub(MAX_ROWS);
        rows.truncate(MAX_ROWS);
        QuitSheet {
            sentence: counts.quit_sentence(),
            rows,
            more: (past > 0).then(|| format!("and {past} more")),
            waiting: counts.waiting_words(),
            focus: cx.focus_handle(),
        }
    }

    /// What it says: its sentence, its rows, what waits.
    #[cfg(test)]
    pub fn words(&self) -> (String, Vec<(String, String)>, Option<String>) {
        let rows = self.rows.iter().map(|(who, what, _)| (who.clone(), what.clone())).collect();
        (self.sentence.clone(), rows, self.waiting.clone())
    }
}

impl Focusable for QuitSheet {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for QuitSheet {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = window.viewport_size();
        let reduce_motion = cx.reduce_motion();
        let rows = self.rows.iter().enumerate().map(|(at, (who, what, hooks))| {
            let state = if *hooks { DotState::Automating } else { DotState::Thinking };
            div()
                .flex()
                .items_center()
                .gap(px(layout::STATUS_DOT_GAP))
                .child(dot(state, SharedString::from(format!("quit-row-dot-{at}")), reduce_motion))
                .child(who.clone())
                .child(div().text_color(colour::TEXT_SECONDARY).child(what.clone()))
        });
        let more = self.more.clone().map(|more| div().text_color(colour::TEXT_SECONDARY).child(more));
        let waiting = self.waiting.clone().map(|waiting| {
            div()
                .mt(px(layout::ROW_GAP))
                .flex()
                .items_center()
                .gap(px(layout::STATUS_DOT_GAP))
                .text_color(colour::TEXT_SECONDARY)
                .child(dot(DotState::Waiting, "quit-waiting-dot", reduce_motion))
                .child(waiting)
        });
        let lines =
            form::dialog_lines().debug_selector(|| "quit-rows".into()).children(rows).children(more).children(waiting);
        let cancel =
            form::cancel_button("quit-cancel").on_click(cx.listener(|_, _, _, cx| cx.emit(QuitChoice::Cancel)));
        let stop =
            form::danger_button("quit-stop", "Stop agents and quit", Some(keymap::shown(Command::ConfirmDelete)))
                .on_click(cx.listener(|_, _, _, cx| cx.emit(QuitChoice::Stop)));
        let keep = form::solid_button("quit-keep", "Keep them working", Some(keymap::shown(Command::Quit)))
            .on_click(cx.listener(|_, _, _, cx| cx.emit(QuitChoice::Keep)));
        let dialog = form::dialog_of_width(viewport, layout::QUIT_DIALOG_WIDTH)
            .id("quit-sheet")
            .debug_selector(|| "quit-sheet".into())
            .key_context(Scope::Dialog.context().unwrap_or_default())
            .track_focus(&self.focus)
            .on_action(cx.listener(|_, _: &ConfirmDelete, _, cx| cx.emit(QuitChoice::Stop)))
            .on_action(cx.listener(|_, _: &crate::Quit, _, cx| cx.emit(QuitChoice::Keep)))
            .child(div().font_weight(text::SEMIBOLD).child("Quit oyez?"))
            .child(
                div()
                    .text_size(px(text::META))
                    .text_color(colour::TEXT_SECONDARY)
                    .child(SharedString::from(self.sentence.clone())),
            )
            .child(lines)
            .child(
                div()
                    .flex()
                    .justify_end()
                    .items_center()
                    .gap(px(layout::SHEET_GAP))
                    .child(cancel)
                    .child(stop)
                    .child(keep),
            );
        form::backdrop("quit-backdrop", viewport)
            .key_context(Scope::Form.context().unwrap_or_default())
            .on_action(cx.listener(|_, _: &Cancel, _, cx| cx.emit(QuitChoice::Cancel)))
            .child(dialog)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{AppContext as _, TestAppContext, size};
    use oyez_core::agents::{Agents, Detail, Report};
    use oyez_core::space::PaneId;
    use oyez_core::task::TaskId;
    use std::path::Path;
    use std::time::SystemTime;

    #[gpui::test]
    fn many_working_are_named_up_to_a_bound_then_counted(cx: &mut TestAppContext) {
        let mut agents = Agents::default();
        let now = SystemTime::now();
        for at in 0..10 {
            agents.report(&TaskId::parse(&format!("task-{at}")).unwrap(), PaneId(at), Report::Working, now);
        }
        let mut live = Live::default();
        live.add_agents(Path::new("/v"), &agents, now);
        let sheet = cx.update(|cx| cx.new(|cx| QuitSheet::new(&live, cx)));
        let (sentence, rows, _) = sheet.read_with(cx, |sheet, _| sheet.words());
        assert!(sentence.starts_with("10 agents are working"), "{sentence}");
        assert_eq!(rows.len(), 8, "the sheet fits the window");
        assert_eq!(sheet.read_with(cx, |sheet, _| sheet.more.clone()).as_deref(), Some("and 2 more"));
    }

    #[gpui::test]
    fn the_dialog_is_drawn_to_the_mockup_s_measures(cx: &mut TestAppContext) {
        let mut agents = Agents::default();
        let claude = Detail { harness: Some("claude".into()), ..Detail::default() };
        let now = SystemTime::now();
        agents.report_with(&TaskId::parse("drag-cards").unwrap(), PaneId(1), Report::Working, claude, now);
        agents.report(&TaskId::parse("pane-layout").unwrap(), PaneId(2), Report::NeedsYou, now);
        let mut live = Live::default();
        live.add_agents(Path::new("/v"), &agents, now);
        let (_, cx) = cx.add_window_view(|_, cx| QuitSheet::new(&live, cx));
        cx.simulate_resize(size(px(1440.), px(900.)));
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let dialog = cx.debug_bounds("quit-sheet").unwrap();
        assert_eq!(
            (dialog.origin.x, dialog.origin.y, dialog.size.width),
            (px(460.), px(200.), px(520.)),
            "520 wide, centred, 200 down"
        );
        let keep = cx.debug_bounds("quit-keep").unwrap();
        assert_eq!(
            (keep.size.height, keep.right()),
            (px(32.), dialog.right() - px(24. + layout::HAIRLINE)),
            "the solid button at the right, inside its border and padding"
        );
        let stop = cx.debug_bounds("quit-stop").unwrap();
        let cancel = cx.debug_bounds("quit-cancel").unwrap();
        assert_eq!((keep.left() - stop.right(), stop.left() - cancel.right()), (px(16.), px(16.)), "16 px apart");
        assert_eq!(keep.top(), stop.top(), "one line");
        assert!(cx.debug_bounds("quit-rows").is_some());
    }
}

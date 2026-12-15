//! What every pane shares (decisions.md §6 Space): its header, one line of meta text over a
//! hairline, a terminal's or a file's; and how a file pane's editor draws.

use gpui::{Div, InteractiveElement, ParentElement, SharedString, Styled, div, px, relative};

use crate::dot::DotState;
use crate::theme::{colour, layout, space, text};

/// What a tab shows of itself in its pane's strip (`oyez-tabs`): its label, its agent's dot,
/// and whether a file in it has changes not saved (`drag.rs*`). A terminal's label is what it is
/// for, after its handle and in grey (`oyez-pane-names`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Face {
    pub handle: Option<SharedString>,
    pub label: SharedString,
    pub dot: Option<DotState>,
    pub unsaved: bool,
}

impl Face {
    /// The tab's name in words: its handle and what it is for (`tamo claude`), else its label.
    pub fn said(&self) -> SharedString {
        match (&self.handle, self.label.is_empty()) {
            (Some(handle), true) => handle.clone(),
            (Some(handle), false) => format!("{handle} {}", self.label).into(),
            (None, _) => self.label.clone(),
        }
    }
}

/// A pane's header row, its contents to add: quiet meta text, padded, over a hairline.
pub fn header() -> Div {
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(space::S8))
        .py(px(layout::PANE_HEADER_PAD.0))
        .px(px(layout::PANE_HEADER_PAD.1))
        .border_b(px(layout::HAIRLINE))
        .border_color(colour::HAIRLINE)
        .text_size(px(text::META))
        .line_height(relative(text::LINE_HEIGHT))
        .text_color(colour::TEXT_SECONDARY)
}

/// A pane's name, in its tab or its header: at most `TAB_LABEL_MOST` wide, cut with an ellipsis.
pub fn name(label: impl Into<SharedString>) -> Div {
    div()
        .debug_selector(|| "pane-name".into())
        .min_w_0()
        .max_w(px(layout::TAB_LABEL_MOST))
        .truncate()
        .child(label.into())
}

/// The tone of a terminal's handle: the text's where its tab is bright (shown, under the pointer,
/// waiting on you) and in its pane's header, else the tab's grey.
pub fn handle_tone(bright: bool) -> gpui::Rgba {
    if bright { colour::TEXT } else { colour::TEXT_SECONDARY }
}

/// A terminal's name, in its tab or its header: its handle (in `handle_tone`), then what it is for
/// in grey, the tab's gap between them, as `oyez-pane-names` draws it; what it is for cut first.
pub fn named(handle: SharedString, what_for: Option<SharedString>, bright: bool) -> Div {
    div()
        .debug_selector(|| "pane-name".into())
        .min_w_0()
        .max_w(px(layout::TAB_LABEL_MOST))
        .flex()
        .items_center()
        .gap(px(layout::TAB_GAP))
        .child(div().debug_selector(|| "pane-handle".into()).flex_none().text_color(handle_tone(bright)).child(handle))
        .children(what_for.map(|what_for| {
            div()
                .debug_selector(|| "pane-what-for".into())
                .min_w_0()
                .truncate()
                .text_color(colour::TEXT_SECONDARY)
                .child(what_for)
        }))
}

/// A pane's `copied`, said in its header for a moment (`COPIED_SAID`) once a selection let go of
/// is copied: a terminal's, a preview's.
#[derive(Default)]
pub struct Copied(Option<gpui::Task<()>>);

impl Copied {
    /// Said from now, for a moment; `slot` finds it again in its owner, to end it.
    pub fn now<T: 'static>(&mut self, slot: fn(&mut T) -> &mut Copied, cx: &mut gpui::Context<T>) {
        self.0 = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(crate::theme::motion::COPIED_SAID).await;
            let _ = this.update(cx, |owner, cx| {
                slot(owner).0 = None;
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// Whether it is said now.
    pub fn is_said(&self) -> bool {
        self.0.is_some()
    }

    /// The word, quiet, while it is said.
    pub fn element(&self) -> Option<gpui::Div> {
        self.0
            .as_ref()
            .map(|_| div().debug_selector(|| "pane-copied".into()).text_color(colour::TEXT_SECONDARY).child("copied"))
    }
}

/// How a pane's text editor draws (the task file, the file reader): the theme's text and ground,
/// the terminal's selection, the blue caret.
pub fn editor_style() -> gpui_base::input::InputEditorStyle {
    gpui_base::input::InputEditorStyle {
        foreground: colour::TEXT.into(),
        muted_foreground: colour::TEXT_SECONDARY.into(),
        background: colour::GROUND.into(),
        border: colour::HAIRLINE.into(),
        selection: crate::theme::terminal::SELECTION.into(),
        caret: colour::YOU.into(),
        highlight_styles: std::sync::Arc::new(Styles),
        ..Default::default()
    }
}

/// The one style an editor asks of its theme by name: a link, under ⌘, in blue (the editor
/// underlines it). Code is not coloured: one family, two tones (§16).
struct Styles;

impl gpui_base::input::HighlightStyleResolver for Styles {
    fn style(&self, name: &str) -> Option<gpui::HighlightStyle> {
        (name == "link_text").then(|| gpui::HighlightStyle { color: Some(colour::YOU.into()), ..Default::default() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_editor_draws_a_link_under_command_in_blue() {
        // The editor underlines what its go-to-definition finds in this style (file_links.rs):
        // with none, nothing is underlined. Blue: something to act on (§16).
        let link = editor_style().highlight_styles.style("link_text").expect("a link's style");
        assert_eq!(link.color, Some(colour::YOU.into()));
        assert_eq!(editor_style().highlight_styles.style("keyword"), None, "nothing else: one family, two tones");
    }

    #[test]
    fn a_handle_is_in_the_text_s_tone_where_its_tab_is_bright_else_the_tab_s_grey() {
        // `oyez-pane-names`: `tamo` in var(--text), `claude` beside it in var(--text-secondary).
        assert_eq!(handle_tone(true), colour::TEXT);
        assert_eq!(handle_tone(false), colour::TEXT_SECONDARY);
    }
}

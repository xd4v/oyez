//! What needs you, in the status bar (decisions.md §16 "Messages"): a `Trouble`'s words in coral,
//! the folder they name ⌘-click away (blue and underlined under ⌘, as any link, the status bar's
//! right saying where it goes), then what you can do, in blue: `try again`, `copy output`.

use std::ops::Range;
use std::path::Path;
use std::rc::Rc;

use gpui::{
    AnyElement, App, EntityId, Global, HighlightStyle, InteractiveElement, InteractiveText, IntoElement, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, StyledText, UnderlineStyle, Window, div, prelude::FluentBuilder,
    px,
};
use oyez_core::words::Trouble;
use oyez_terminal::links::Opens;

use crate::theme::{colour, layout};

/// What a click on an action does.
pub type Act = Rc<dyn Fn(&mut Window, &mut App)>;

/// What a trouble offers to do about it: its words, in blue, and what a click does.
pub struct Action {
    pub label: &'static str,
    pub act: Act,
}

/// The output copied last, by the trouble's selector: its link says `copied` for a moment.
#[derive(Default)]
struct Copied(Option<String>);

impl Global for Copied {}

/// `trouble` in the status bar: its words, the folder they name a link under ⌘ (`view` is who
/// says so to the status bar's right), then `actions`, and `copy output` when a tool printed any.
pub fn element(
    trouble: &Trouble,
    selector: String,
    view: EntityId,
    actions: Vec<Action>,
    window: &Window,
    cx: &App,
) -> AnyElement {
    let words = SharedString::from(trouble.words.clone());
    let link = trouble.folder.clone().and_then(|folder| Some((named(&words, &folder)?, folder)));
    let words_selector = format!("{selector}-words");
    let said: AnyElement = match link {
        None => div().debug_selector(move || words_selector).child(words).into_any_element(),
        Some((range, folder)) => {
            let opens = Opens::Folder(folder.clone());
            let window_id = window.window_handle().window_id();
            let pointed =
                window.modifiers().platform && crate::pointed::pointed(window_id, cx).as_ref() == Some(&opens);
            let look = HighlightStyle {
                color: Some(colour::YOU.into()),
                underline: Some(UnderlineStyle { thickness: px(1.), ..UnderlineStyle::default() }),
                ..HighlightStyle::default()
            };
            let text = StyledText::new(words).with_highlights(pointed.then(|| (range.clone(), look)));
            let over = range.clone();
            let text = InteractiveText::new(SharedString::from(format!("{selector}-text")), text)
                .on_hover(move |index, _, window, cx| {
                    let on = index.is_some_and(|index| over.contains(&index)).then(|| opens.clone());
                    crate::pointed::point(window.window_handle().window_id(), view, on, cx);
                })
                .on_click(vec![range], move |_, window, cx| {
                    if window.modifiers().platform {
                        cx.open_with_system(&folder);
                    }
                });
            div().debug_selector(move || words_selector).child(text).into_any_element()
        }
    };
    let copied = cx.try_global::<Copied>().and_then(|copied| copied.0.as_deref()) == Some(selector.as_str());
    let copy = trouble.output.clone().map(|output| {
        let (selector, label) = (selector.clone(), if copied { "copied" } else { "copy output" });
        let act: Act = Rc::new(move |_, cx| copy_output(&output, &selector, cx));
        Action { label, act }
    });
    let mut line = div()
        .debug_selector({
            let selector = selector.clone();
            move || selector
        })
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(layout::STATUS_DOT_GAP))
        .child(said);
    for action in actions.into_iter().chain(copy) {
        let id = format!("{selector}-{}", action.label.replace(' ', "-"));
        let done = action.label == "copied";
        let act = action.act.clone();
        line = line.child(div().text_color(colour::QUIET).child("\u{b7}")).child(
            div()
                .id(SharedString::from(id.clone()))
                .debug_selector(move || id)
                .text_color(if done { colour::TEXT_SECONDARY } else { colour::YOU })
                .when(!done, |link| link.cursor_pointer().hover(|link| link.text_color(colour::YOU_HOVER)))
                .on_click(move |_, window, cx| act(window, cx))
                .child(action.label),
        );
    }
    line.into_any_element()
}

/// What a tool printed, to the clipboard; its link says `copied` for a moment.
fn copy_output(output: &str, selector: &str, cx: &mut App) {
    cx.write_to_clipboard(gpui::ClipboardItem::new_string(output.to_string()));
    cx.default_global::<Copied>().0 = Some(selector.to_string());
    cx.refresh_windows();
    let selector = selector.to_string();
    cx.spawn(async move |cx| {
        cx.background_executor().timer(crate::theme::motion::COPIED_SAID).await;
        cx.update(|cx| {
            if cx.default_global::<Copied>().0.as_deref() == Some(selector.as_str()) {
                cx.default_global::<Copied>().0 = None;
                cx.refresh_windows();
            }
        });
    })
    .detach();
}

/// Where `words` name `folder`, by its name: the first time, as a word of its own.
pub fn named(words: &str, folder: &Path) -> Option<Range<usize>> {
    let name = folder.file_name()?.to_str()?;
    // A name goes on through these: `org/api` and `web-api` are other names than `api`. A full
    // stop after it ends a sentence.
    let goes_on = |c: char, after: bool| c.is_alphanumeric() || "-_/".contains(c) || (!after && c == '.');
    words.match_indices(name).map(|(at, _)| at..at + name.len()).find(|range| {
        let before = words[..range.start].chars().next_back();
        let after = words[range.end..].chars().next();
        !before.is_some_and(|c| goes_on(c, false)) && !after.is_some_and(|c| goes_on(c, true))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Modifiers, TestAppContext, VisualTestContext};

    struct Said(Trouble);

    impl gpui::Render for Said {
        fn render(&mut self, window: &mut Window, cx: &mut gpui::Context<Self>) -> impl IntoElement {
            let view = cx.entity_id();
            div().size_full().child(element(&self.0, "said".into(), view, Vec::new(), window, cx))
        }
    }

    #[gpui::test]
    fn copy_output_copies_what_the_tool_printed_and_says_so_for_a_moment(cx: &mut TestAppContext) {
        let trouble = Trouble::new("acme/api could not be cloned.").printed("fatal: repository not found\n");
        let (_, cx) = cx.add_window_view(|_, _| Said(trouble));
        cx.run_until_parked();
        let copy = cx.debug_bounds("said-copy-output").expect("copy output, beside its words");
        cx.simulate_click(copy.center(), Modifiers::default());
        cx.run_until_parked();
        let copied = cx.update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()));
        assert_eq!(copied.as_deref(), Some("fatal: repository not found\n"));
        assert!(cx.debug_bounds("said-copied").is_some(), "copied, said");
        cx.executor().advance_clock(crate::theme::motion::COPIED_SAID);
        cx.run_until_parked();
        assert!(cx.debug_bounds("said-copy-output").is_some(), "and back");
        let (_, cx) = cx.add_window_view(|_, _| Said(Trouble::new("Said.")));
        cx.run_until_parked();
        assert!(cx.debug_bounds("said-copy-output").is_none(), "nothing printed, nothing to copy");
    }

    #[gpui::test]
    fn the_folder_a_trouble_names_is_a_link_where_its_name_is(cx: &mut TestAppContext) {
        let folder = std::path::PathBuf::from("/w/core/fix/skills");
        let words = "The skills folder in this task is not a copy of acme/skills, so oyez left it alone.";
        let trouble = Trouble::new(words).at(&folder);
        let (_, cx) = cx.add_window_view(|_, _| Said(trouble));
        cx.run_until_parked();
        let said: &mut VisualTestContext = cx;
        let bounds = said.debug_bounds("said-words").expect("its words");
        // The name's letters, a little in: `The ` is four cells of twelve.
        let over = bounds.origin + gpui::point(bounds.size.width * (5.5 / words.len() as f32), bounds.size.height / 2.);
        said.simulate_mouse_move(over, None, Modifiers::command());
        said.run_until_parked();
        let window = said.update(|window, _| window.window_handle().window_id());
        let pointed = said.update(|_, cx| crate::pointed::pointed(window, cx));
        assert_eq!(pointed, Some(Opens::Folder(folder)), "the status bar says where a \u{2318}-click goes");
        let past = bounds.origin + gpui::point(bounds.size.width * 0.9, bounds.size.height / 2.);
        said.simulate_mouse_move(past, None, Modifiers::command());
        said.run_until_parked();
        assert_eq!(said.update(|_, cx| crate::pointed::pointed(window, cx)), None, "off the name, nothing");
    }

    #[test]
    fn a_folder_is_named_by_its_name_as_a_word_of_its_own() {
        let words = "The api folder in this task is not a copy of org/api, so oyez left it alone.";
        assert_eq!(named(words, Path::new("/w/core/fix/api")), Some(4..7));
        let words = "This task has no copy of org/api: its branch is checked out in the api folder.";
        assert_eq!(named(words, Path::new("/src/api")), Some(67..70), "not inside org/api");
        assert_eq!(named("Nothing named here.", Path::new("/src/api")), None);
        assert_eq!(named("The web-api folder", Path::new("/src/api")), None, "web-api is another name");
    }
}

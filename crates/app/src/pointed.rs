//! Where a link goes (`oyez-link-address`): while ⌘ is held over one, the view under the pointer
//! says what a click opens, and its window's status bar says it, in place of the branch.

use std::collections::HashMap;

use gpui::{
    AnyElement, App, Context, EntityId, Global, HighlightStyle, InteractiveElement, IntoElement, ParentElement, Styled,
    StyledText, Window, WindowId, div, px, svg,
};
use oyez_terminal::links::{self, Opens};

use crate::theme::{colour, layout};

/// What each window's pointer is on, and the view that said so.
#[derive(Default)]
struct Pointed(HashMap<WindowId, (EntityId, Opens)>);

impl Global for Pointed {}

/// `view`, in `window`, is on a link that opens `opens`, or on none. Nothing is told when nothing
/// changed, and a view saying it is on none leaves what another said since.
pub fn point(window: WindowId, view: EntityId, opens: Option<Opens>, cx: &mut App) {
    let now = cx.try_global::<Pointed>().and_then(|pointed| pointed.0.get(&window));
    match opens {
        Some(opens) if now != Some(&(view, opens.clone())) => {
            cx.default_global::<Pointed>().0.insert(window, (view, opens));
        }
        None if now.is_some_and(|(by, _)| *by == view) => {
            cx.global_mut::<Pointed>().0.remove(&window);
        }
        _ => {}
    }
}

/// `view` is gone: what it said goes with it.
pub fn forget(view: EntityId, cx: &mut App) {
    let said = cx.try_global::<Pointed>().is_some_and(|pointed| pointed.0.values().any(|(by, _)| *by == view));
    if said {
        cx.global_mut::<Pointed>().0.retain(|_, (by, _)| *by != view);
    }
}

/// What `window`'s pointer is on, if a view said.
pub fn pointed(window: WindowId, cx: &App) -> Option<Opens> {
    cx.try_global::<Pointed>()?.0.get(&window).map(|(_, opens)| opens.clone())
}

/// `V` draws again when what a window's pointer is on changes: the window's chrome.
pub fn redraws<V: 'static>(cx: &mut Context<V>) {
    cx.observe_global::<Pointed>(|_, cx| cx.notify()).detach();
}

/// What the status bar says while ⌘ is held over a link in `window`: `open`, the open lock for a
/// web page sent without https, then where it goes, its host bright, cut in the middle when it
/// does not fit. Nothing once ⌘ is let go, whatever a view still says.
pub fn said(window: &Window, cx: &App) -> Option<AnyElement> {
    if !window.modifiers().platform {
        return None;
    }
    let said = links::said(&pointed(window.window_handle().window_id(), cx)?, std::env::home_dir().as_deref());
    let text = if said.in_finder { format!("{} in Finder", said.text) } else { said.text };
    let bright = HighlightStyle { color: Some(colour::TEXT.into()), ..HighlightStyle::default() };
    let lock = said.insecure.then(|| {
        svg()
            .debug_selector(|| "link-lock".into())
            .path("icons/lock-open.svg")
            .flex_none()
            .size(px(layout::LINK_LOCK))
            .text_color(colour::FAILED)
    });
    let element = div()
        .debug_selector(|| "link-said".into())
        .min_w_0()
        .flex()
        .items_center()
        .justify_end()
        .gap(px(layout::STATUS_LINK_GAP))
        .text_color(colour::TEXT_SECONDARY)
        .child(div().flex_none().child("open"))
        .children(lock)
        .child(
            div()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis_middle()
                .child(StyledText::new(text).with_highlights([(said.bright, bright)])),
        );
    Some(element.into_any_element())
}

#[cfg(test)]
mod tests {
    use gpui::{AppContext, TestAppContext};

    use super::*;

    fn window(cx: &mut TestAppContext) -> WindowId {
        cx.add_empty_window().update(|window, _| window.window_handle().window_id())
    }

    #[gpui::test]
    fn a_link_pointed_at_is_its_window_s_until_its_view_says_otherwise(cx: &mut TestAppContext) {
        let (one, two) = (window(cx), window(cx));
        let views = cx.update(|cx| [cx.new(|_| ()), cx.new(|_| ())].map(|view| view.entity_id()));
        let url = |to: &str| Some(Opens::Url(to.into()));
        cx.update(|cx| {
            point(one, views[0], url("https://a.example"), cx);
            assert_eq!(pointed(one, cx), url("https://a.example"));
            assert_eq!(pointed(two, cx), None, "its own window's only");
            // The pointer went to another view, which found a link before the first let go.
            point(one, views[1], url("https://b.example"), cx);
            point(one, views[0], None, cx);
            assert_eq!(pointed(one, cx), url("https://b.example"), "not the first view's to take back");
            point(one, views[1], None, cx);
            assert_eq!(pointed(one, cx), None);
            point(two, views[0], url("https://c.example"), cx);
            forget(views[0], cx);
            assert_eq!(pointed(two, cx), None, "gone with its view");
        });
    }

    #[gpui::test]
    fn the_status_bar_is_told_only_when_what_is_pointed_at_changes(cx: &mut TestAppContext) {
        let window = window(cx);
        let view = cx.update(|cx| cx.new(|_| ()).entity_id());
        let told = std::rc::Rc::new(std::cell::Cell::new(0));
        let heard = told.clone();
        let _watching = cx.update(|cx| cx.observe_global::<Pointed>(move |_| heard.set(heard.get() + 1)));
        let url = Some(Opens::Url("https://a.example".into()));
        cx.update(|cx| {
            point(window, view, url.clone(), cx);
            point(window, view, url.clone(), cx);
        });
        cx.run_until_parked();
        assert_eq!(told.get(), 1, "once, however often the view says the same");
        cx.update(|cx| point(window, view, None, cx));
        cx.update(|cx| point(window, view, None, cx));
        cx.update(|cx| forget(view, cx));
        cx.run_until_parked();
        assert_eq!(told.get(), 2);
    }
}

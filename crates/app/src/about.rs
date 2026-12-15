//! About oyez (decisions.md §2 About, `mockups/oyez-about.html`): asked for, as `oyez --help` is,
//! so it says what `--help` says, at medium volume. The box once at the top, its two lines with
//! the version, then `licences`, the notices of everything the app ships in the file reader.

use std::path::{Path, PathBuf};

use gpui::{
    App, AppContext, Bounds, Context, FocusHandle, Focusable, InteractiveElement, IntoElement, KeyDownEvent,
    ParentElement, Render, StatefulInteractiveElement, Styled, TitlebarOptions, Window, WindowBounds, WindowHandle,
    WindowOptions, div, point, px, size, svg,
};

use crate::chrome::Chrome;
use crate::reader::ReaderView;
use crate::theme::{colour, layout, text};

gpui::actions!(about, [OpenAbout]);

/// What `--help` opens with under the box (`oyez_core::banner`), said here the same.
pub const HEADLINE: &str = "NEVER LEAVE AN AGENT WAITING.";
pub const CLOSE: &str = "Your agents work. You decide.";

/// The windows while they are open: asked again, the same one comes forward.
struct Open {
    about: Option<WindowHandle<AboutView>>,
    licences: Option<WindowHandle<Chrome>>,
}

impl gpui::Global for Open {}

/// Brings `handle` forward, if it is still open.
fn forward<V: 'static>(handle: Option<WindowHandle<V>>, cx: &mut App) -> bool {
    handle.is_some_and(|handle| handle.update(cx, |_, window, _| window.activate_window()).is_ok())
}

/// A window of a fixed `size`, centred, its traffic lights where the app's are, named `title`.
fn options(title: &str, (width, height): (f32, f32), resizable: bool, cx: &App) -> WindowOptions {
    let (light_x, light_y) = crate::chrome::traffic_light_position();
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(width), px(height)), cx))),
        titlebar: Some(TitlebarOptions {
            title: Some(title.to_string().into()),
            appears_transparent: true,
            traffic_light_position: Some(point(px(light_x), px(light_y))),
        }),
        is_resizable: resizable,
        is_minimizable: resizable,
        ..Default::default()
    }
}

/// Opens About (the app's menu, ⇧⌘P), or brings it forward.
pub fn open(cx: &mut App) {
    if forward(cx.try_global::<Open>().and_then(|open| open.about), cx) {
        return;
    }
    let size = (layout::ABOUT_WIDTH, layout::ABOUT_HEIGHT);
    let opened = cx.open_window(options("About oyez", size, false, cx), |window, cx| {
        let view = cx.new(AboutView::new);
        window.focus(&view.focus_handle(cx), cx);
        view
    });
    if let Ok(handle) = opened {
        let licences = cx.try_global::<Open>().and_then(|open| open.licences);
        cx.set_global(Open { about: Some(handle), licences });
    }
}

/// Where the bundle keeps the licences (`xtask::licences`), from where the app runs: its
/// `Contents/MacOS/`, so `Contents/Resources/`.
pub fn licences_file(executable: &Path) -> PathBuf {
    let macos = executable.parent().unwrap_or(Path::new(""));
    macos.parent().unwrap_or(Path::new("")).join("Resources").join("licences.txt")
}

/// Opens the licences in the file reader, in a window of their own, or brings it forward.
pub fn open_licences(cx: &mut App) {
    if forward(cx.try_global::<Open>().and_then(|open| open.licences), cx) {
        return;
    }
    let path = licences_file(&std::env::current_exe().unwrap_or_default());
    let opened = cx.open_window(options("Licences", layout::LICENCES_SIZE, true, cx), |window, cx| {
        let reader = cx.new(|cx| ReaderView::new(path, "licences".into(), None, None, window, cx));
        window.focus(&reader.focus_handle(cx), cx);
        cx.new(|_| Chrome {
            main: Some(Box::new(move |_, _| reader.clone().into_any_element())),
            bare: true,
            title: Some("Licences".into()),
            padded: false,
            ..Chrome::default()
        })
    });
    if let Ok(handle) = opened {
        let about = cx.try_global::<Open>().and_then(|open| open.about);
        cx.set_global(Open { about, licences: Some(handle) });
    }
}

/// The box's slab for a `width`: its height and its letters' inset (across, down), each as its
/// master has it, scaled.
pub fn slab(width: f32) -> (f32, (f32, f32)) {
    let (master_width, master_height) = layout::BOX_MASTER;
    let scale = width / master_width;
    (master_height * scale, (layout::BOX_INSET.0 * scale, layout::BOX_INSET.1 * scale))
}

/// Whether a key closes About: Escape, or ⌘W, as any window of its own.
pub fn closes(keystroke: &gpui::Keystroke) -> bool {
    let modifiers = &keystroke.modifiers;
    match keystroke.key.as_str() {
        "escape" => modifiers.number_of_modifiers() == 0,
        "w" => modifiers.platform && modifiers.number_of_modifiers() == 1,
        _ => false,
    }
}

pub struct AboutView {
    focus: FocusHandle,
}

impl AboutView {
    fn new(cx: &mut Context<Self>) -> AboutView {
        AboutView { focus: cx.focus_handle() }
    }
}

impl Focusable for AboutView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for AboutView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let (_, (inset_x, inset_y)) = slab(layout::ABOUT_BOX_WIDTH);
        let the_box = div()
            .debug_selector(|| "about-box".into())
            .flex_none()
            .w(px(layout::ABOUT_BOX_WIDTH))
            .h(px(layout::ABOUT_BOX_HEIGHT))
            .px(px(inset_x))
            .py(px(inset_y))
            .bg(colour::BONE)
            .child(svg().path("icons/box.svg").size_full().text_color(colour::GROUND));
        let lines = div()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .child(div().debug_selector(|| "about-headline".into()).font_weight(text::SEMIBOLD).child(HEADLINE))
                    .child(
                        div()
                            .debug_selector(|| "about-version".into())
                            .ml_auto()
                            .text_color(colour::TEXT_SECONDARY)
                            .child(env!("CARGO_PKG_VERSION")),
                    ),
            )
            .child(CLOSE);
        let licences = div()
            .id("about-licences")
            .debug_selector(|| "about-licences".into())
            .cursor_pointer()
            .text_color(colour::YOU)
            .hover(|link| link.text_color(colour::YOU_HOVER))
            .on_click(|_, _, cx| open_licences(cx))
            .child("licences");
        div()
            .size_full()
            .track_focus(&self.focus)
            .on_key_down(|event: &KeyDownEvent, window, cx| {
                if closes(&event.keystroke) {
                    cx.stop_propagation();
                    window.remove_window();
                }
            })
            .flex()
            .flex_col()
            .bg(colour::GROUND)
            .text_color(colour::TEXT)
            .font_family(text::FAMILY)
            .text_size(px(text::BODY))
            .line_height(gpui::relative(text::LINE_HEIGHT))
            // The traffic lights' room, as a bare window's title bar, with no hairline under it.
            .child(div().flex_none().h(px(layout::TITLE_BAR_HEIGHT)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(layout::ABOUT_PAD))
                    .px(px(layout::ABOUT_PAD))
                    .pb(px(layout::ABOUT_PAD))
                    .child(the_box)
                    .child(lines)
                    .child(
                        div()
                            .flex()
                            .pt(px(layout::ABOUT_FOOT_PAD))
                            .border_t(px(layout::HAIRLINE))
                            .border_color(colour::HAIRLINE)
                            .text_size(px(text::META))
                            .child(licences),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Keystroke, TestAppContext};

    #[test]
    fn the_box_keeps_its_master_s_proportions_at_any_width() {
        let (height, (x, y)) = slab(522.0);
        assert_eq!((height, x, y), (172.0, 50.0, 36.0));
        let (height, (x, y)) = slab(261.0);
        assert_eq!((height, x, y), (86.0, 25.0, 18.0));
        assert_eq!(slab(layout::ABOUT_BOX_WIDTH).0.round(), layout::ABOUT_BOX_HEIGHT, "About's, on whole pixels");
    }

    #[test]
    fn the_licences_are_in_the_bundle_s_resources() {
        assert_eq!(
            licences_file(Path::new("/Applications/oyez.app/Contents/MacOS/oyez-app")),
            Path::new("/Applications/oyez.app/Contents/Resources/licences.txt")
        );
    }

    #[test]
    fn escape_and_command_w_close_it_and_nothing_else_does() {
        let key = |keys: &'static str| closes(&Keystroke::parse(keys).unwrap());
        assert!(key("escape") && key("cmd-w"));
        assert!(!key("shift-escape") && !key("cmd-shift-w") && !key("w") && !key("cmd-q"));
    }

    #[test]
    fn it_says_what_help_says_under_the_box() {
        let header = oyez_core::banner::header(
            &oyez_core::banner::Terminal { columns: 80, term: Some("xterm-256color".into()), ..Default::default() },
            "0.2.0",
        );
        let words = header.join("\n");
        assert!(words.contains(HEADLINE) && words.contains(CLOSE), "{words}");
    }

    #[gpui::test]
    fn the_box_spans_the_window_inside_its_padding_and_the_window_holds_all_of_it(cx: &mut TestAppContext) {
        let (_view, cx) = cx.add_window_view(|_, cx| AboutView::new(cx));
        let the_box = cx.debug_bounds("about-box").unwrap();
        assert_eq!(the_box.size, size(px(layout::ABOUT_BOX_WIDTH), px(layout::ABOUT_BOX_HEIGHT)));
        assert_eq!(the_box.origin, point(px(layout::ABOUT_PAD), px(layout::TITLE_BAR_HEIGHT)));
        for part in ["about-headline", "about-version", "about-licences"] {
            assert!(cx.debug_bounds(part).is_some(), "{part}");
        }
        let licences = cx.debug_bounds("about-licences").unwrap();
        let bottom = licences.origin.y + licences.size.height + px(layout::ABOUT_PAD);
        assert_eq!(bottom, px(layout::ABOUT_HEIGHT), "nothing cut, no room left over");
    }

    #[gpui::test]
    fn asked_again_the_same_window_comes_forward_and_escape_closes_it(cx: &mut TestAppContext) {
        cx.update(open);
        cx.update(open);
        assert_eq!(cx.windows().len(), 1);
        let window = cx.windows()[0];
        cx.simulate_keystrokes(window, "escape");
        cx.run_until_parked();
        assert!(cx.windows().is_empty());
        cx.update(open);
        assert_eq!(cx.windows().len(), 1, "opens again once closed");
    }

    #[gpui::test]
    fn licences_open_from_about_in_a_reader_window_of_their_own_once(cx: &mut TestAppContext) {
        cx.update(gpui_base::init);
        cx.update(open);
        let about = cx.windows()[0];
        let cx = &mut gpui::VisualTestContext::from_window(about, cx);
        for _ in 0..2 {
            cx.update(|window, cx| window.draw(cx).clear(cx));
            let link = cx.debug_bounds("about-licences").unwrap();
            cx.simulate_click(link.center(), gpui::Modifiers::default());
            cx.run_until_parked();
        }
        assert_eq!(cx.windows().len(), 2, "About and the licences, once");
    }
}

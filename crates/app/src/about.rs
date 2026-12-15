//! About oyez (decisions.md §2 About, `mockups/oyez-about.html`): asked for, as `oyez --help` is,
//! so it says what `--help` says, at medium volume. The box once at the top, its two lines with
//! the version, then `licences`, the notices of everything the app ships in the file reader.

use std::path::{Path, PathBuf};

use gpui::{
    App, AppContext, Bounds, Context, FocusHandle, Focusable, InteractiveElement, IntoElement, KeyDownEvent,
    ParentElement, Render, StatefulInteractiveElement, Styled, TitlebarOptions, Window, WindowBounds, WindowHandle,
    WindowOptions, div, point, px, size, svg,
};

use oyez_core::banner::{CLOSE, HEADLINE};
use oyez_core::words::Trouble;

use crate::chrome::Chrome;
use crate::reader::ReaderView;
use crate::theme::{colour, layout, text};

gpui::actions!(about, [OpenAbout]);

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
    match opened {
        Ok(handle) => {
            let licences = cx.try_global::<Open>().and_then(|open| open.licences);
            cx.set_global(Open { about: Some(handle), licences });
        }
        Err(why) => {
            let trouble = Trouble::new(oyez_core::say!("About could not open. Try again from the oyez menu."));
            crate::vaults::say(trouble.printed(why.to_string()), None, cx);
        }
    }
}

/// Where the bundle the app runs from keeps the licences (`xtask::licences`); `None` outside one
/// (`cargo run`), which has none.
pub fn licences_file(executable: &Path) -> Option<PathBuf> {
    let bundle = oyez_core::updates::bundle_of(executable)?;
    Some(bundle.join("Contents/Resources").join(oyez_core::updates::LICENCES_FILE))
}

/// What `licences` says run outside a bundle (`cargo run`), which has none: only a developer
/// sees it.
fn outside_a_bundle() -> String {
    oyez_core::say!(
        "This oyez runs outside its app, which holds the licences. Run cargo xtask bundle, then open the app."
    )
}

/// Opens the licences of the bundle this app runs from, in the file reader, in a window of their
/// own, or brings it forward; run outside a bundle, says there are none.
pub fn open_licences(cx: &mut App) {
    match std::env::current_exe().ok().and_then(|executable| licences_file(&executable)) {
        Some(path) => show_licences(path, cx),
        None => crate::vaults::say(Trouble::new(outside_a_bundle()), None, cx),
    }
}

/// Shows the licences at `path` in their window, or brings it forward.
fn show_licences(path: PathBuf, cx: &mut App) {
    if forward(cx.try_global::<Open>().and_then(|open| open.licences), cx) {
        return;
    }
    let opened = cx.open_window(options("Licences", layout::LICENCES_SIZE, true, cx), |window, cx| {
        let reader = cx.new(|cx| {
            let mut reader = ReaderView::new(path, "licences".into(), None, None, window, cx);
            // A file in the signed bundle: read, never edited.
            reader.set_read_only(cx);
            reader
        });
        window.focus(&reader.focus_handle(cx), cx);
        cx.new(|_| Chrome {
            // ⌘W closes it; Escape stays the reader's (its find bar).
            main: Some(Box::new(move |_, _| {
                div()
                    .size_full()
                    .on_key_down(|event: &KeyDownEvent, window, cx| {
                        if command_w(&event.keystroke) {
                            cx.stop_propagation();
                            window.remove_window();
                        }
                    })
                    .child(reader.clone())
                    .into_any_element()
            })),
            bare: true,
            title: Some("Licences".into()),
            padded: false,
            ..Chrome::default()
        })
    });
    match opened {
        Ok(handle) => {
            let about = cx.try_global::<Open>().and_then(|open| open.about);
            cx.set_global(Open { about, licences: Some(handle) });
        }
        Err(why) => {
            let trouble = Trouble::new(oyez_core::say!("The licences could not open. Try again from About."));
            crate::vaults::say(trouble.printed(why.to_string()), None, cx);
        }
    }
}

/// The box's slab for a `width`: its height and its letters' inset (across, down), each as its
/// master has it, scaled.
pub fn slab(width: f32) -> (f32, (f32, f32)) {
    let (master_width, master_height) = layout::BOX_MASTER;
    let scale = width / master_width;
    (master_height * scale, (layout::BOX_INSET.0 * scale, layout::BOX_INSET.1 * scale))
}

/// Whether a key is ⌘W, which closes a window of its own: About, the licences.
pub fn command_w(keystroke: &gpui::Keystroke) -> bool {
    keystroke.key == "w" && keystroke.modifiers.platform && keystroke.modifiers.number_of_modifiers() == 1
}

/// Whether a key closes About: ⌘W, or Escape, which About has no other use for.
pub fn closes(keystroke: &gpui::Keystroke) -> bool {
    let escape = keystroke.key == "escape" && keystroke.modifiers.number_of_modifiers() == 0;
    escape || command_w(keystroke)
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
            licences_file(Path::new("/Applications/oyez.app/Contents/MacOS/oyez-app")).as_deref(),
            Some(Path::new("/Applications/oyez.app/Contents/Resources/licences.txt"))
        );
        assert_eq!(licences_file(Path::new("/src/oyez/target/debug/oyez-app")), None, "run outside a bundle");
    }

    #[test]
    fn escape_and_command_w_close_it_and_nothing_else_does() {
        let key = |keys: &'static str| closes(&Keystroke::parse(keys).unwrap());
        assert!(key("escape") && key("cmd-w"));
        assert!(!key("shift-escape") && !key("cmd-shift-w") && !key("w") && !key("cmd-q"));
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
    fn licences_open_in_a_reader_window_of_their_own_once(cx: &mut TestAppContext) {
        cx.update(gpui_base::init);
        let dir = crate::test_support::TempDir::new();
        dir.write("licences.txt", "MIT\n");
        let path = dir.0.join("licences.txt");
        cx.update(|cx| show_licences(path.clone(), cx));
        cx.update(|cx| show_licences(path.clone(), cx));
        assert_eq!(cx.windows().len(), 1);
    }

    #[gpui::test]
    fn licences_asked_from_about_outside_a_bundle_say_there_are_none(cx: &mut TestAppContext) {
        cx.update(open);
        let about = cx.windows()[0];
        let cx = &mut gpui::VisualTestContext::from_window(about, cx);
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let link = cx.debug_bounds("about-licences").unwrap();
        cx.simulate_click(link.center(), gpui::Modifiers::default());
        cx.run_until_parked();
        assert_eq!(cx.windows().len(), 1, "no window on a file that is not there");
        let said = cx.update(|_, cx| crate::vaults::trouble(cx).map(|(trouble, _)| trouble.words.clone()));
        assert_eq!(said, Some(outside_a_bundle()));
    }

    #[gpui::test]
    fn command_w_closes_the_licences_and_escape_does_not(cx: &mut TestAppContext) {
        // Escape is the reader's own (its find bar).
        cx.update(gpui_base::init);
        let dir = crate::test_support::TempDir::new();
        dir.write("licences.txt", "MIT\n");
        cx.update(|cx| show_licences(dir.0.join("licences.txt"), cx));
        let licences = cx.windows()[0];
        cx.run_until_parked();
        cx.simulate_keystrokes(licences, "escape");
        assert_eq!(cx.windows().len(), 1);
        cx.simulate_keystrokes(licences, "cmd-w");
        cx.run_until_parked();
        assert!(cx.windows().is_empty());
    }
}

//! The menu bar item oyez stays in while its window is closed (`oyez-menu-bar`, decisions.md §6):
//! a dot and a count for what works, what waits on you and the hooks running, its dots breathing
//! as the board's; its menu, each of them to go to. Thin AppKit wiring: what it says is
//! `core::live`'s, what a click does is `away`'s.

use std::rc::Rc;

use crate::theme::layout::{DOT, MENU_BAR_DOT_GAP, MENU_BAR_GROUP_GAP, MENU_BAR_PAD};

/// What its menu asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// It is opening: fill it as things are now.
    Opening,
    /// A row, by its place among those `fill` was given.
    Open(usize),
    OpenOyez,
    Quit,
}

/// What the app does when its menu asks.
pub type Handler = Rc<dyn Fn(Event)>;

/// Where the item's dots and counts go along it, from each count's width: each dot's start and its
/// count's, and the item's length. With no count (nothing running), its one ring, padded.
pub fn place(widths: &[f64]) -> (Vec<(f64, f64)>, f64) {
    let (dot, pad) = (f64::from(DOT), f64::from(MENU_BAR_PAD));
    if widths.is_empty() {
        return (Vec::new(), pad + dot + pad);
    }
    let mut x = pad;
    let mut at = Vec::with_capacity(widths.len());
    for (index, width) in widths.iter().enumerate() {
        if index > 0 {
            x += f64::from(MENU_BAR_GROUP_GAP);
        }
        let dot_at = x;
        x += dot + f64::from(MENU_BAR_DOT_GAP);
        at.push((dot_at, x));
        x += width;
    }
    (at, x + pad)
}

#[cfg(target_os = "macos")]
pub use mac::{fill, hide, set, show};

#[cfg(not(target_os = "macos"))]
pub fn show(_: Handler) {}
#[cfg(not(target_os = "macos"))]
pub fn set(_: &[(oyez_core::live::Kind, usize)], _: &str, _: bool) {}
#[cfg(not(target_os = "macos"))]
pub fn fill(_: &str, _: &[(oyez_core::live::Kind, String, String)], _: bool) {}
#[cfg(not(target_os = "macos"))]
pub fn hide() {}

#[cfg(target_os = "macos")]
mod mac {
    use std::cell::{Cell, OnceCell, RefCell};

    use gpui::Rgba;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, ProtocolObject};
    use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
    use objc2_app_kit::{
        NSAutoresizingMaskOptions, NSBezierPath, NSColor, NSEvent, NSFont, NSMenu, NSMenuDelegate, NSMenuItem,
        NSResponder, NSStatusBar, NSStatusItem, NSTextField, NSVariableStatusItemLength, NSView,
    };
    use objc2_foundation::{NSNumber, NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString, ns_string};
    use objc2_quartz_core::{
        CABasicAnimation, CAMediaTiming, CAMediaTimingFunction, kCAMediaTimingFunctionEaseInEaseOut,
    };
    use oyez_core::live::Kind;

    use super::{Event, Handler, place};
    use crate::theme::layout::{
        DOT, MENU_BAR_LIME_RING, MENU_BAR_PAD, MENU_ROW_GAP, MENU_ROW_HEIGHT, MENU_ROW_HIGHLIGHT, MENU_ROW_INSET,
    };
    use crate::theme::{colour, motion};

    /// The item while it shows, what it shows, and who hears its menu.
    struct Shown {
        item: Retained<NSStatusItem>,
        menu: Retained<NSMenu>,
        target: Retained<Target>,
        handler: Handler,
        /// What the item draws now: drawn again only when it changes, so a breath never restarts.
        drawn: Option<(Vec<(Kind, usize)>, bool)>,
    }

    thread_local! {
        static SHOWN: RefCell<Option<Shown>> = const { RefCell::new(None) };
    }

    /// Tells the app, holding nothing borrowed: what it does may fill the menu or take the item away.
    fn tell(event: Event) {
        let handler = SHOWN.with_borrow(|shown| shown.as_ref().map(|shown| shown.handler.clone()));
        if let Some(handler) = handler {
            handler(event);
        }
    }

    define_class!(
        // SAFETY: NSObject has no subclassing requirements, and `Target` does not implement Drop.
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        struct Target;

        // SAFETY: no requirements.
        unsafe impl NSObjectProtocol for Target {}

        // SAFETY: the signature is NSMenuDelegate's.
        unsafe impl NSMenuDelegate for Target {
            #[unsafe(method(menuNeedsUpdate:))]
            fn menu_needs_update(&self, _menu: &NSMenu) {
                tell(Event::Opening);
            }
        }

        impl Target {
            #[unsafe(method(openOyez:))]
            fn open_oyez(&self, _sender: Option<&AnyObject>) {
                tell(Event::OpenOyez);
            }

            #[unsafe(method(stopAndQuit:))]
            fn stop_and_quit(&self, _sender: Option<&AnyObject>) {
                tell(Event::Quit);
            }

            /// A row clicked, told once its menu has closed (`RowView::mouseUp`).
            #[unsafe(method(openRow:))]
            fn open_row(&self, row: &NSNumber) {
                tell(Event::Open(row.as_usize()));
            }
        }
    );

    impl Target {
        fn new(main_thread: MainThreadMarker) -> Retained<Target> {
            let this = Target::alloc(main_thread).set_ivars(());
            // SAFETY: NSObject's init.
            unsafe { msg_send![super(this), init] }
        }
    }

    struct RowIvars {
        index: Cell<usize>,
        /// Its task and what it does, coloured as its highlight asks.
        labels: OnceCell<[Retained<NSTextField>; 2]>,
    }

    define_class!(
        // SAFETY: NSView has no subclassing requirements, and `RowView` does not implement Drop.
        #[unsafe(super(NSView, NSResponder, NSObject))]
        #[thread_kind = MainThreadOnly]
        #[ivars = RowIvars]
        struct RowView;

        // SAFETY: no requirements.
        unsafe impl NSObjectProtocol for RowView {}

        impl RowView {
            /// A row of a menu is a view of ours, so its dot can breathe: it draws its own highlight,
            /// as macOS draws a menu's, and its words in the highlight's colours.
            #[unsafe(method(drawRect:))]
            fn draw_rect(&self, _dirty: NSRect) {
                let lit = self.enclosingMenuItem().is_some_and(|item| item.isHighlighted());
                if lit {
                    let (inset, radius) = MENU_ROW_HIGHLIGHT;
                    let bounds = self.bounds();
                    let rect = NSRect::new(
                        NSPoint::new(f64::from(inset), 0.0),
                        NSSize::new(bounds.size.width - 2.0 * f64::from(inset), bounds.size.height),
                    );
                    NSColor::selectedContentBackgroundColor().setFill();
                    let radius = f64::from(radius);
                    NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(rect, radius, radius).fill();
                }
                if let Some([task, what]) = self.ivars().labels.get() {
                    let (task_colour, what_colour) = match lit {
                        true => (NSColor::selectedMenuItemTextColor(), NSColor::selectedMenuItemTextColor()),
                        false => (NSColor::labelColor(), NSColor::secondaryLabelColor()),
                    };
                    task.setTextColor(Some(&task_colour));
                    what.setTextColor(Some(&what_colour));
                }
            }

            /// Its menu closes, then the app hears the row: after the menu's own tracking ends, as a
            /// menu's own items are, so nothing is taken from under the open menu.
            #[unsafe(method(mouseUp:))]
            fn mouse_up(&self, _event: &NSEvent) {
                // SAFETY: the item is in its menu while the menu tracks the click.
                if let Some(menu) = self.enclosingMenuItem().and_then(|item| unsafe { item.menu() }) {
                    menu.cancelTracking();
                }
                let index = NSNumber::new_usize(self.ivars().index.get());
                SHOWN.with_borrow(|shown| {
                    if let Some(shown) = shown {
                        // SAFETY: `openRow:` is Target's, taking an NSNumber; a delay of 0 runs it in
                        // the default run loop mode, once the menu's tracking is over.
                        let _: () = unsafe {
                            msg_send![&*shown.target, performSelector: sel!(openRow:), withObject: &*index, afterDelay: 0.0f64]
                        };
                    }
                });
            }
        }
    );

    impl RowView {
        fn new(index: usize, frame: NSRect, main_thread: MainThreadMarker) -> Retained<RowView> {
            let this =
                RowView::alloc(main_thread).set_ivars(RowIvars { index: Cell::new(index), labels: OnceCell::new() });
            // SAFETY: NSView's designated initializer.
            unsafe { msg_send![super(this), initWithFrame: frame] }
        }
    }

    /// Shows the item, empty until `set`; `handler` hears its menu.
    pub fn show(handler: Handler) {
        let Some(main_thread) = MainThreadMarker::new() else { return };
        if SHOWN.with_borrow(Option::is_some) {
            return;
        }
        let item = NSStatusBar::systemStatusBar().statusItemWithLength(NSVariableStatusItemLength);
        let menu = NSMenu::new(main_thread);
        menu.setAutoenablesItems(false);
        let target = Target::new(main_thread);
        menu.setDelegate(Some(ProtocolObject::from_ref(&*target)));
        item.setMenu(Some(&menu));
        SHOWN.set(Some(Shown { item, menu, target, handler, drawn: None }));
    }

    /// What the item shows: a dot and a count for each kind there is, none an empty ring; `tip`
    /// under the pointer. Drawn again only when it changes.
    pub fn set(shown: &[(Kind, usize)], tip: &str, breathes: bool) {
        let Some(main_thread) = MainThreadMarker::new() else { return };
        SHOWN.with_borrow_mut(|state| {
            let Some(state) = state else { return };
            let wanted = (shown.to_vec(), breathes);
            if state.drawn.as_ref() == Some(&wanted) {
                return;
            }
            let Some(button) = state.item.button(main_thread) else { return };
            for view in button.subviews().iter() {
                view.removeFromSuperview();
            }
            let font = NSFont::menuBarFontOfSize(0.0);
            let counts: Vec<Retained<NSTextField>> = shown
                .iter()
                .map(|(_, count)| {
                    let label = NSTextField::labelWithString(&NSString::from_str(&count.to_string()), main_thread);
                    label.setFont(Some(&font));
                    label.sizeToFit();
                    label
                })
                .collect();
            let widths: Vec<f64> = counts.iter().map(|label| label.frame().size.width).collect();
            let (at, length) = place(&widths);
            let height = NSStatusBar::systemStatusBar().thickness();
            let dot_y = (height - f64::from(DOT)) / 2.0;
            if shown.is_empty() {
                button.addSubview(&dot(None, NSPoint::new(f64::from(MENU_BAR_PAD), dot_y), false, main_thread));
            }
            for (((kind, _), label), (dot_x, label_x)) in shown.iter().zip(&counts).zip(&at) {
                button.addSubview(&dot(Some(*kind), NSPoint::new(*dot_x, dot_y), breathes, main_thread));
                let label_height = label.frame().size.height;
                label.setFrameOrigin(NSPoint::new(*label_x, (height - label_height) / 2.0));
                button.addSubview(label);
            }
            state.item.setLength(length);
            button.setToolTip(Some(&NSString::from_str(tip)));
            state.drawn = Some(wanted);
        });
    }

    /// Its menu as it opens: `line`, then each row (its kind, its task, what it does), each kind
    /// apart, then Open oyez and Stop agents and quit.
    pub fn fill(line: &str, rows: &[(Kind, String, String)], breathes: bool) {
        let Some(main_thread) = MainThreadMarker::new() else { return };
        SHOWN.with_borrow(|state| {
            let Some(state) = state else { return };
            let menu = &state.menu;
            menu.removeAllItems();
            let header = NSMenuItem::new(main_thread);
            header.setTitle(&NSString::from_str(line));
            header.setEnabled(false);
            menu.addItem(&header);
            let font = NSFont::menuFontOfSize(0.0);
            let label = |text: &str| {
                let label = NSTextField::labelWithString(&NSString::from_str(text), main_thread);
                label.setFont(Some(&font));
                label.sizeToFit();
                label
            };
            let labels: Vec<[Retained<NSTextField>; 2]> =
                rows.iter().map(|(_, task, what)| [label(task), label(what)]).collect();
            let (inset, gap, dot_size) = (f64::from(MENU_ROW_INSET), f64::from(MENU_ROW_GAP), f64::from(DOT));
            let width = labels
                .iter()
                .map(|[task, what]| {
                    inset + dot_size + gap + task.frame().size.width + gap + what.frame().size.width + inset
                })
                .fold(0.0, f64::max);
            let height = f64::from(MENU_ROW_HEIGHT);
            let mut last = None;
            for (index, ((kind, _, _), [task, what])) in rows.iter().zip(labels).enumerate() {
                if last != Some(*kind) {
                    menu.addItem(&NSMenuItem::separatorItem(main_thread));
                    last = Some(*kind);
                }
                let row =
                    RowView::new(index, NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(width, height)), main_thread);
                row.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable);
                row.addSubview(&dot(
                    Some(*kind),
                    NSPoint::new(inset, (height - dot_size) / 2.0),
                    breathes,
                    main_thread,
                ));
                let mut x = inset + dot_size + gap;
                for label in [&task, &what] {
                    let size = label.frame().size;
                    label.setFrameOrigin(NSPoint::new(x, (height - size.height) / 2.0));
                    row.addSubview(label);
                    x += size.width + gap;
                }
                let _ = row.ivars().labels.set([task, what]);
                let item = NSMenuItem::new(main_thread);
                item.setView(Some(&row));
                menu.addItem(&item);
            }
            menu.addItem(&NSMenuItem::separatorItem(main_thread));
            for (title, action) in [("Open oyez", sel!(openOyez:)), ("Stop agents and quit", sel!(stopAndQuit:))] {
                // SAFETY: each action is Target's, taking its sender.
                let item = unsafe {
                    NSMenuItem::initWithTitle_action_keyEquivalent(
                        NSMenuItem::alloc(main_thread),
                        &NSString::from_str(title),
                        Some(action),
                        ns_string!(""),
                    )
                };
                // SAFETY: the target lives as long as the menu (both in `Shown`).
                unsafe { item.setTarget(Some(&state.target)) };
                menu.addItem(&item);
            }
        });
    }

    /// Takes the item away.
    pub fn hide() {
        if let Some(shown) = SHOWN.take() {
            NSStatusBar::systemStatusBar().removeStatusItem(&shown.item);
        }
    }

    /// A dot, its kind's colour, at `at`: lime working (ringed, to be seen on a light menu bar), blue
    /// waiting, violet hooks; none, the empty ring. Working and hooks breathe as the board's do,
    /// animated by Core Animation in the window server: oyez does no work a frame.
    fn dot(kind: Option<Kind>, at: NSPoint, breathes: bool, main_thread: MainThreadMarker) -> Retained<NSView> {
        let size = f64::from(DOT);
        let view = NSView::initWithFrame(NSView::alloc(main_thread), NSRect::new(at, NSSize::new(size, size)));
        view.setWantsLayer(true);
        let Some(layer) = view.layer() else { return view };
        layer.setCornerRadius(size / 2.0);
        match kind {
            Some(kind) => {
                let fill = match kind {
                    Kind::Working => colour::AGENT,
                    Kind::Waiting => colour::YOU,
                    Kind::Hooks => colour::AUTOMATION,
                };
                layer.setBackgroundColor(Some(&ns_colour(fill).CGColor()));
                if kind == Kind::Working {
                    let (width, alpha) = MENU_BAR_LIME_RING;
                    let ring = NSColor::colorWithSRGBRed_green_blue_alpha(0.0, 0.0, 0.0, f64::from(alpha));
                    layer.setBorderWidth(f64::from(width));
                    layer.setBorderColor(Some(&ring.CGColor()));
                }
                if breathes && kind != Kind::Waiting {
                    layer.addAnimation_forKey(&breath(), Some(ns_string!("breath")));
                }
            }
            None => {
                layer.setBorderWidth(1.0);
                layer.setBorderColor(Some(&ns_colour(colour::IDLE_RING).CGColor()));
            }
        }
        view
    }

    /// The board's breath (`dot::breath_opacity`): from its floor up to full and back, eased in and
    /// out, for ever.
    fn breath() -> Retained<CABasicAnimation> {
        let breath = CABasicAnimation::animationWithKeyPath(Some(ns_string!("opacity")));
        // SAFETY: an opacity animates between numbers.
        unsafe {
            breath.setFromValue(Some(&NSNumber::new_f32(motion::BREATH_FLOOR)));
            breath.setToValue(Some(&NSNumber::new_f32(1.0)));
        }
        breath.setDuration(motion::BREATH.as_secs_f64() / 2.0);
        breath.setAutoreverses(true);
        breath.setRepeatCount(f32::INFINITY);
        // SAFETY: a constant of Core Animation's, always there.
        let ease = unsafe { kCAMediaTimingFunctionEaseInEaseOut };
        breath.setTimingFunction(Some(&CAMediaTimingFunction::functionWithName(ease)));
        breath
    }

    fn ns_colour(colour: Rgba) -> Retained<NSColor> {
        let channel = |value: f32| f64::from(value);
        NSColor::colorWithSRGBRed_green_blue_alpha(
            channel(colour.r),
            channel(colour.g),
            channel(colour.b),
            channel(colour.a),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_count_follows_its_dot_and_the_next_dot_follows_a_gap() {
        let (at, length) = place(&[7.0, 14.0]);
        assert_eq!(at, [(8.0, 18.0), (33.0, 43.0)], "padded 8, 4 from a dot to its count, 8 to the next dot");
        assert_eq!(length, 65.0, "the last count, then the padding");
    }

    #[test]
    fn nothing_running_is_one_ring_padded() {
        assert_eq!(place(&[]), (Vec::new(), 22.0));
    }
}

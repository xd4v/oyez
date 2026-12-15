//! A row dragged among its list's rows to put them in another order: the vaults in their menu
//! (decisions.md §4), the boards in the sidebar (§6). One behaviour for both: veiled where it was,
//! its copy under the pointer, a blue hairline where it lands; Escape lets go of it where it
//! started.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{Bounds, Div, Hsla, Pixels, Point, canvas, div, px};

use crate::theme::{colour, layout};

/// A list's rows, as a drag among them needs them.
#[derive(Default)]
pub struct Rows {
    /// The row being dragged, while it is.
    dragging: Option<usize>,
    /// Where it lands if let go now: the gap before the row there (the count, after the last).
    landing: Option<usize>,
    /// Each row's place as last painted: where a drag lands, how wide its copy is.
    measured: Rc<RefCell<Vec<Bounds<Pixels>>>>,
}

impl Rows {
    /// The list holds `count` rows this frame.
    pub fn count(&self, count: usize) {
        self.measured.borrow_mut().resize(count, Bounds::default());
    }

    /// The row at `at` starts being dragged.
    pub fn start(&mut self, at: usize) {
        self.dragging = Some(at);
    }

    /// The drag is over, however it ended.
    pub fn end(&mut self) {
        (self.dragging, self.landing) = (None, None);
    }

    pub fn dragging(&self) -> Option<usize> {
        self.dragging
    }

    /// Where the row dragged, now at `from`, would land, the pointer at `pointer`: among the rows
    /// while it is over the `list`, nowhere outside it. Its veil follows it there (a row that came
    /// or went meanwhile moves it). Whether either changed.
    pub fn over(&mut self, from: usize, pointer: Point<Pixels>, list: Bounds<Pixels>) -> bool {
        let middles: Vec<f32> = self.measured.borrow().iter().map(|row| f32::from(row.center().y)).collect();
        let landing = list.contains(&pointer).then(|| landing(from, f32::from(pointer.y), &middles)).flatten();
        let changed = landing != self.landing || self.dragging != Some(from);
        (self.landing, self.dragging) = (landing, Some(from));
        changed
    }

    /// Let go: where it lands (the gap before the row there), if it moves.
    pub fn drop(&mut self) -> Option<usize> {
        self.landing.take()
    }

    /// How wide the row at `at` was painted: its copy is as wide.
    pub fn width(&self, at: usize) -> Option<Pixels> {
        self.measured.borrow().get(at).map(|row| row.size.width)
    }

    /// The blue hairline on the row at `at` of `count`: over it (`true`), under the last
    /// (`false`), or none.
    pub fn line(&self, at: usize, count: usize) -> Option<bool> {
        match self.landing {
            Some(slot) if slot == at => Some(true),
            Some(slot) if slot == count && at + 1 == count => Some(false),
            _ => None,
        }
    }

    /// What measures the row at `at` as it paints: a child of the row, over all of it.
    pub fn measure(&self, at: usize) -> impl IntoElement {
        let measured = self.measured.clone();
        canvas(
            move |bounds, _, _| {
                if let Some(row) = measured.borrow_mut().get_mut(at) {
                    *row = bounds;
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
    }
}

/// The veil over a dragged row where it was: its own `ground`, so it reads at 65% (as the board
/// veils a dragged task).
pub fn veil(ground: Hsla, selector: &'static str) -> Div {
    div()
        .debug_selector(move || selector.into())
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .rounded(px(layout::RADIUS))
        .bg(ground.opacity(1.0 - colour::DRAGGED_ROW_STRENGTH))
}

/// The blue hairline where a dragged row lands: over its row, or under the last.
pub fn line(over: bool, selector: &'static str) -> Div {
    let line = div().debug_selector(move || selector.into()).absolute().left_0().right_0();
    let line = if over { line.top_0() } else { line.bottom_0() };
    line.h(px(layout::HAIRLINE)).bg(colour::YOU)
}

/// Where the row dragged from `from` lands with the pointer at height `y`, the rows' middles at
/// `middles`: the gap before the first row whose middle is below the pointer, else after the last;
/// `None` where letting go would leave it where it is.
fn landing(from: usize, y: f32, middles: &[f32]) -> Option<usize> {
    let slot = middles.iter().position(|middle| y < *middle).unwrap_or(middles.len());
    oyez_core::settings::moved_to(from, slot, middles.len()).map(|_| slot)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dragged_row_lands_in_the_gap_the_pointer_is_nearest() {
        // Three rows, 30 px each: their middles.
        let middles = [15.0, 45.0, 75.0];
        assert_eq!(landing(2, 10.0, &middles), Some(0), "over the first row's top half: above it");
        assert_eq!(landing(2, 40.0, &middles), Some(1), "between the first and the second");
        assert_eq!(landing(0, 80.0, &middles), Some(3), "past the last row's middle: after it");
        assert_eq!(landing(0, 400.0, &middles), Some(3), "below the rows, over Open a folder: after the last");
        assert_eq!(landing(1, 20.0, &middles), None, "the gap over itself: nothing moves");
        assert_eq!(landing(1, 50.0, &middles), None, "the gap under itself: nothing moves");
        assert_eq!(landing(0, -20.0, &middles), None);
    }

    #[test]
    fn the_hairline_is_over_the_row_it_lands_before_or_under_the_last() {
        let mut rows = Rows { landing: Some(1), ..Rows::default() };
        assert_eq!((rows.line(0, 3), rows.line(1, 3), rows.line(2, 3)), (None, Some(true), None));
        rows.landing = Some(3);
        assert_eq!((rows.line(1, 3), rows.line(2, 3)), (None, Some(false)), "after the last: under it");
        rows.end();
        assert_eq!(rows.line(1, 3), None);
    }
}

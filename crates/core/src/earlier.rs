//! What a terminal showed earlier: the lines a program drew over, kept so search finds them once
//! they are off the screen (docs/plans/search-conversations.md). One rule: a line is kept when it
//! leaves the screen after showing for about half a second. Pure: the reader hands it what each
//! look at the screen saw (`oyez_terminal::screen::Glance`), with the time.

use std::collections::{HashMap, HashSet, VecDeque};
use std::time::{Duration, SystemTime};

/// How long a line shows before it is worth keeping: longer than a spinner's frame or a word an
/// agent is still typing, shorter than anyone takes to read it.
pub const KEEP_AFTER: Duration = Duration::from_millis(500);

/// How many of the last lines kept a line that grows is compared with: a screen's lines leave
/// together, so its earlier self is among the last few.
const GREW_WITHIN: usize = 8;

/// The most text kept for a pane: about 20,000 lines of what agents say.
pub const MAX_KEPT_BYTES: usize = 2 * 1024 * 1024;

/// A line's hash, as a look takes it and a kept line keeps it: FNV-1a over its bytes, small, fast,
/// and the same on every run, so a line kept before a relaunch is known after it.
pub fn hash(line: &str) -> u64 {
    line.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3))
}

/// A line the screen no longer shows, and when it left.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    pub hash: u64,
    pub text: String,
    pub left: SystemTime,
}

/// A line on screen at the last look: since when it is known to show, when it was last seen, and
/// its row, so lines leaving together are kept top to bottom.
struct Shown {
    hash: u64,
    text: String,
    since: SystemTime,
    last: SystemTime,
    row: usize,
}

pub struct Earlier {
    shown: HashMap<u64, Shown>,
    kept: VecDeque<Kept>,
    /// The hashes of the lines kept: a line kept is not kept again.
    known: HashSet<u64>,
    /// The bytes of text kept, and the most there may be: past it the oldest lines are dropped.
    bytes: usize,
    limit: usize,
    looks: u64,
    /// When the pane was last cleared (⌘K): nothing counts as shown before it.
    cleared: Option<SystemTime>,
}

impl Default for Earlier {
    fn default() -> Earlier {
        Earlier::within(MAX_KEPT_BYTES)
    }
}

impl Earlier {
    pub fn within(limit: usize) -> Earlier {
        Earlier {
            shown: HashMap::new(),
            kept: VecDeque::new(),
            known: HashSet::new(),
            bytes: 0,
            limit,
            looks: 0,
            cleared: None,
        }
    }

    /// Starting with the lines kept before (a pane's, when its space reopens), oldest first.
    pub fn with(mut self, before: Vec<Kept>) -> Earlier {
        for line in before {
            if !self.known.contains(&line.hash) {
                self.keep(line);
            }
        }
        self
    }

    /// Keeps a line not kept yet, the oldest dropped past the bound.
    fn keep(&mut self, line: Kept) {
        self.known.insert(line.hash);
        self.bytes += line.text.len();
        self.kept.push_back(line);
        while self.bytes > self.limit {
            let Some(oldest) = self.kept.pop_front() else { break };
            self.forget(&oldest);
        }
    }

    /// Whether the line with this hash was on screen at the last look: its text is not needed again.
    pub fn shows(&self, hash: u64) -> bool {
        self.shown.contains_key(&hash)
    }

    /// A look at the screen at `at`, still for `still_for` before it (nothing drawn since the last
    /// batch): the hash of each line on it, top to bottom, and the text of those it did not show
    /// at the look before.
    pub fn look(
        &mut self,
        at: SystemTime,
        still_for: Duration,
        rows: &[u64],
        new: impl IntoIterator<Item = (u64, String)>,
    ) {
        self.looks += 1;
        let since = at.checked_sub(still_for).unwrap_or(at).max(self.cleared.unwrap_or(SystemTime::UNIX_EPOCH));
        for (hash, text) in new {
            self.shown.insert(hash, Shown { hash, text, since, last: at, row: 0 });
        }
        for (row, hash) in rows.iter().enumerate() {
            if let Some(line) = self.shown.get_mut(hash) {
                line.last = at;
                line.row = row;
            }
        }
        let mut gone: Vec<Shown> = Vec::new();
        self.shown.retain(|_, line| {
            let still = line.last == at;
            if !still {
                gone.push(Shown { text: std::mem::take(&mut line.text), ..*line });
            }
            still
        });
        gone.sort_by_key(|line| (line.last, line.row));
        for line in gone {
            let long_enough = line.last.duration_since(line.since).unwrap_or_default() >= KEEP_AFTER;
            if long_enough && !self.known.contains(&line.hash) {
                self.drop_what_grew_into(&line);
                self.keep(Kept { hash: line.hash, text: line.text, left: line.last });
            }
        }
    }

    /// A line that grew on its row (a reply paused mid-line) is kept once, whole: a line kept
    /// just before this one showed, that this one starts with, is dropped. Only the last few
    /// kept are looked at, and only those that left within `KEEP_AFTER` of it showing.
    fn drop_what_grew_into(&mut self, line: &Shown) {
        let after = line.since.checked_sub(KEEP_AFTER).unwrap_or(line.since);
        let start = self.kept.len().saturating_sub(GREW_WITHIN);
        let grew = (start..self.kept.len()).rev().find(|&at| {
            let kept = &self.kept[at];
            kept.left >= after && kept.text.len() < line.text.len() && line.text.starts_with(&kept.text)
        });
        if let Some(earlier) = grew.and_then(|at| self.kept.remove(at)) {
            self.forget(&earlier);
        }
    }

    /// A line no longer kept: its bytes are free, and it may be kept again.
    fn forget(&mut self, line: &Kept) {
        self.bytes -= line.text.len();
        self.known.remove(&line.hash);
    }

    /// The pane cleared at `at` (⌘K): what it kept is forgotten, and what it shows now counts as
    /// shown only from now, so the clear drawing over it keeps none of it.
    pub fn clear(&mut self, at: SystemTime) {
        self.kept.clear();
        self.known.clear();
        self.bytes = 0;
        for line in self.shown.values_mut() {
            line.since = line.since.max(at);
        }
        self.cleared = Some(at);
    }

    /// How many looks it has been given: what keeping costs a pane's reader.
    pub fn looks(&self) -> u64 {
        self.looks
    }

    /// The lines kept, oldest first.
    pub fn kept(&self) -> impl Iterator<Item = &Kept> {
        self.kept.iter()
    }
}

/// Kept lines as text to keep on disk, oldest first: when each left (milliseconds since 1970),
/// a tab, then the line, a line break in it read as a space.
pub fn written<'a>(lines: impl IntoIterator<Item = &'a Kept>) -> String {
    let mut text = String::new();
    for line in lines {
        let ms = line.left.duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_millis();
        text.push_str(&format!("{ms}\t{}\n", line.text.replace('\n', " ")));
    }
    text
}

/// Kept lines read back from `written`'s text; a line it cannot read is skipped.
pub fn read(text: &str) -> Vec<Kept> {
    text.lines()
        .filter_map(|line| {
            let (ms, text) = line.split_once('\t')?;
            let left = SystemTime::UNIX_EPOCH + Duration::from_millis(ms.parse().ok()?);
            Some(Kept { hash: hash(text), text: text.to_string(), left })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    fn at(ms: u64) -> SystemTime {
        UNIX_EPOCH + Duration::from_millis(ms)
    }

    /// A look at `ms` of a screen still for `still` ms, showing `lines`, as the reader makes it:
    /// the text only of the lines not shown at the look before.
    fn look(earlier: &mut Earlier, ms: u64, still: u64, lines: &[&str]) {
        let rows: Vec<u64> = lines.iter().map(|line| hash(line)).collect();
        let new: Vec<(u64, String)> =
            lines.iter().filter(|line| !earlier.shows(hash(line))).map(|line| (hash(line), line.to_string())).collect();
        earlier.look(at(ms), Duration::from_millis(still), &rows, new);
    }

    fn kept(earlier: &Earlier) -> Vec<(&str, SystemTime)> {
        earlier.kept().map(|line| (line.text.as_str(), line.left)).collect()
    }

    #[test]
    fn a_line_drawn_over_after_half_a_second_is_kept_with_when_it_left() {
        let mut earlier = Earlier::default();
        look(&mut earlier, 0, 0, &["first", "footer"]);
        look(&mut earlier, 600, 10, &["first", "footer"]);
        look(&mut earlier, 700, 10, &["second", "footer"]);
        assert_eq!(kept(&earlier), [("first", at(600))], "last seen at 600: it left after");
        assert_eq!(earlier.looks(), 3);
    }

    #[test]
    fn a_line_shown_for_less_than_half_a_second_is_not_kept() {
        // A spinner's frames, a looked line each.
        let mut earlier = Earlier::default();
        for (frame, glyph) in ["-", "\\", "|", "/", "-"].iter().enumerate() {
            look(&mut earlier, frame as u64 * 100, 10, &[&format!("{glyph} Working"), "footer"]);
        }
        assert_eq!(kept(&earlier), []);
    }

    #[test]
    fn a_screen_still_before_a_look_counts_as_shown() {
        // Drawn at 50, not looked at until 10 s later, just before it is drawn over: shown 10 s.
        let mut earlier = Earlier::default();
        look(&mut earlier, 0, 0, &["prompt"]);
        look(&mut earlier, 10_000, 9_950, &["why does the rate limit only hit on push?"]);
        look(&mut earlier, 10_100, 5, &["Thinking"]);
        assert_eq!(
            kept(&earlier),
            [("why does the rate limit only hit on push?", at(10_000))],
            "the prompt drawn over at once"
        );
    }

    #[test]
    fn a_line_kept_is_not_kept_again_when_it_shows_again() {
        // A full-screen agent scrolls its view away from a line and back, or draws it all again.
        let mut earlier = Earlier::default();
        look(&mut earlier, 0, 0, &["The rate limit resets at 14:02."]);
        look(&mut earlier, 1_000, 10, &["The rate limit resets at 14:02."]);
        look(&mut earlier, 1_100, 10, &["Running tests"]);
        look(&mut earlier, 2_000, 10, &["The rate limit resets at 14:02."]);
        look(&mut earlier, 3_000, 10, &["The rate limit resets at 14:02."]);
        look(&mut earlier, 3_100, 10, &["Done"]);
        assert_eq!(kept(&earlier), [("The rate limit resets at 14:02.", at(1_000))]);
    }

    #[test]
    fn a_line_that_grows_is_kept_once_whole() {
        // An agent's reply pauses mid-line for a second, then finishes it on the same row.
        let mut earlier = Earlier::default();
        look(&mut earlier, 0, 0, &["The rate limit", "footer"]);
        look(&mut earlier, 1_000, 10, &["The rate limit", "footer"]);
        look(&mut earlier, 1_100, 10, &["The rate limit resets at 14:02.", "footer"]);
        look(&mut earlier, 2_000, 10, &["The rate limit resets at 14:02.", "footer"]);
        look(&mut earlier, 2_100, 10, &["Running tests", "footer"]);
        assert_eq!(kept(&earlier), [("The rate limit resets at 14:02.", at(2_000))]);
    }

    #[test]
    fn a_line_kept_long_before_is_not_taken_for_one_that_grew() {
        let mut earlier = Earlier::default();
        look(&mut earlier, 0, 0, &["error"]);
        look(&mut earlier, 1_000, 10, &["error"]);
        look(&mut earlier, 1_100, 10, &["ok"]);
        look(&mut earlier, 60_000, 10, &["error: the rate limit"]);
        look(&mut earlier, 61_000, 10, &["error: the rate limit"]);
        look(&mut earlier, 61_100, 10, &["ok"]);
        assert_eq!(kept(&earlier), [("error", at(1_000)), ("error: the rate limit", at(61_000))]);
    }

    #[test]
    fn what_is_kept_is_bounded_the_oldest_dropped_first() {
        let mut earlier = Earlier::within(25);
        for (n, line) in ["first line", "second line", "third line"].iter().enumerate() {
            let start = n as u64 * 2_000;
            look(&mut earlier, start, 0, &[line]);
            look(&mut earlier, start + 1_000, 10, &[line]);
            look(&mut earlier, start + 1_100, 10, &[]);
        }
        assert_eq!(kept(&earlier), [("second line", at(3_000)), ("third line", at(5_000))], "21 bytes of 25");
        // Dropped, it is no longer known: it is kept again when it shows again.
        look(&mut earlier, 10_000, 0, &["first line"]);
        look(&mut earlier, 11_000, 10, &["first line"]);
        look(&mut earlier, 11_100, 10, &[]);
        assert_eq!(kept(&earlier), [("third line", at(5_000)), ("first line", at(11_000))]);
    }

    #[test]
    fn it_starts_with_the_lines_kept_before_still_bounded_and_never_kept_twice() {
        let before = ["old line one", "old line two", "old line three"]
            .iter()
            .enumerate()
            .map(|(n, text)| Kept { hash: hash(text), text: text.to_string(), left: at(n as u64) })
            .collect();
        let mut earlier = Earlier::within(30).with(before);
        assert_eq!(kept(&earlier), [("old line two", at(1)), ("old line three", at(2))], "the latest within 30 bytes");
        look(&mut earlier, 10_000, 0, &["old line three"]);
        look(&mut earlier, 11_000, 10, &["old line three"]);
        look(&mut earlier, 11_100, 10, &[]);
        assert_eq!(kept(&earlier).len(), 2, "known: not kept again");
    }

    #[test]
    fn kept_lines_are_written_as_text_and_read_back_what_cannot_be_read_skipped() {
        let lines: Vec<Kept> = [("why does the rate limit\tonly hit on push?", 1_765_000_000_123), ("two\nlines", 5)]
            .iter()
            .map(|(text, ms)| Kept { hash: hash(text), text: text.to_string(), left: at(*ms) })
            .collect();
        let written = written(&lines);
        assert_eq!(written, "1765000000123\twhy does the rate limit\tonly hit on push?\n5\ttwo lines\n");
        let read = read(&format!("{written}not a line\n12x\tnor this\n\n"));
        assert_eq!(
            read.iter().map(|line| (line.text.as_str(), line.left, line.hash)).collect::<Vec<_>>(),
            [
                (
                    "why does the rate limit\tonly hit on push?",
                    at(1_765_000_000_123),
                    hash("why does the rate limit\tonly hit on push?")
                ),
                ("two lines", at(5), hash("two lines")),
            ]
        );
    }

    #[test]
    fn clearing_the_pane_forgets_what_it_kept_and_what_it_clears_is_not_kept() {
        let mut earlier = Earlier::default();
        look(&mut earlier, 0, 0, &["old answer"]);
        look(&mut earlier, 1_000, 10, &["old answer"]);
        look(&mut earlier, 1_100, 10, &["export TOKEN=s3cret"]);
        look(&mut earlier, 4_000, 10, &["export TOKEN=s3cret"]);
        assert_eq!(kept(&earlier), [("old answer", at(1_000))]);
        // ⌘K at 5 s; the shell clears its screen in the batch after, a look before it.
        earlier.clear(at(5_000));
        look(&mut earlier, 5_100, 1_100, &["export TOKEN=s3cret"]);
        look(&mut earlier, 5_200, 10, &["$"]);
        assert_eq!(kept(&earlier), [], "nothing kept, the line cleared not kept");
        look(&mut earlier, 7_000, 10, &["$"]);
        look(&mut earlier, 7_100, 10, &["next"]);
        assert_eq!(kept(&earlier), [("$", at(7_000))], "keeping goes on after");
    }
}

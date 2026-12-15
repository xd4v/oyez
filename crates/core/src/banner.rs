//! The box in block characters, for a terminal (`positioning.md` §8): `OYEZ.` knocked out of a
//! bone slab, drawn from the master's own outlines (`brand/oyez/assets/Logos/oyez-box-bone.svg`)
//! for the cell it is printed in, so its proportions hold whatever the terminal's rows. Hinted as
//! a font is: every glyph on whole dots, a stroke the same number of dots wherever it is.

/// How finely a cell is split: octants (2 dots across, 4 down) where the terminal draws them
/// itself, oyez's; quadrants (2 by 2) anywhere, every monospace font having them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dots {
    Quadrants,
    Octants,
}

/// What the terminal the banner is printed in says of itself.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Terminal {
    /// Its width in columns.
    pub columns: usize,
    /// A cell's width and height in pixels, when it says (`TIOCGWINSZ`'s pixels over its cells).
    pub cell: Option<(f32, f32)>,
    /// `TERM`, `TERM_PROGRAM` and `COLORTERM`.
    pub term: Option<String>,
    pub program: Option<String>,
    pub colour: Option<String>,
}

/// What the box is followed by, under it: the headline, then the close. Said the same in About
/// (decisions.md §2 About).
pub const HEADLINE: &str = "NEVER LEAVE AN AGENT WAITING.";
pub const CLOSE: &str = "Your agents work. You decide.";

/// The lines `oyez --help` opens with (`positioning.md` §8, `brand/oyez/assets/Terminal/`): the
/// box 80 columns wide, or 40 in a narrower terminal, then the headline in bold with `version`
/// at the 80th column, then the close; under 40 columns ` OYEZ. ` in reverse video; with
/// `TERM=dumb`, the words alone. In bone where the terminal has true colour, else in its own
/// text colour; never lime, blue, coral or violet.
pub fn header(terminal: &Terminal, version: &str) -> Vec<String> {
    const BOLD: &str = "\u{1b}[1m";
    const REVERSE: &str = "\u{1b}[7m";
    const BONE: &str = "\u{1b}[38;2;236;232;223m";
    const RESET: &str = "\u{1b}[0m";
    if terminal.term.as_deref() == Some("dumb") {
        return vec![format!("OYEZ. {version}")];
    }
    let columns = match terminal.columns {
        80.. => 80,
        40.. => 40,
        _ => return vec![format!("{REVERSE}{BOLD} OYEZ. {RESET} {version}")],
    };
    // A cell twice as tall as wide when the terminal does not say.
    let cell = terminal.cell.filter(|(w, h)| *w > 0.0 && *h > 0.0).unwrap_or((1.0, 2.0));
    let dots = if terminal.program.as_deref() == Some("oyez") { Dots::Octants } else { Dots::Quadrants };
    let bone = matches!(terminal.colour.as_deref(), Some("truecolor" | "24bit"));
    let mut lines: Vec<String> = draw(columns, cell, dots)
        .into_iter()
        .map(|row| if bone { format!("{BONE}{row}{RESET}") } else { row })
        .collect();
    lines.push(match columns {
        80 => format!("{BOLD}{HEADLINE}{version:>width$}{RESET}", width = 80 - HEADLINE.len()),
        _ => format!("{BOLD}{HEADLINE}{RESET}"),
    });
    lines.extend([CLOSE.to_string(), String::new()]);
    lines
}

/// The box, `columns` wide, a line a row, for cells `cell` (width, height) in shape.
pub fn draw(columns: usize, cell: (f32, f32), dots: Dots) -> Vec<String> {
    let down = match dots {
        Dots::Quadrants => 2,
        Dots::Octants => 4,
    };
    let slab = slab(columns, cell, down);
    slab.chunks(down)
        .map(|rows| {
            (0..columns)
                .map(|column| {
                    let on = |row: usize, side: usize| u8::from(rows[row][column * 2 + side]);
                    match dots {
                        Dots::Quadrants => {
                            crate::blocks::quadrant(on(0, 0) | on(0, 1) << 1 | on(1, 0) << 2 | on(1, 1) << 3)
                        }
                        Dots::Octants => {
                            crate::blocks::octant((0..8).fold(0, |all, dot| all | on(dot / 2, dot % 2) << dot))
                        }
                    }
                })
                .collect()
        })
        .collect()
}

/// The master's units: the letters stand on `CAP` and span `LEFT` to `RIGHT`; the slab pads them
/// `PAD` across and down (its viewBox, -34 -36 522 172).
const CAP: f32 = 100.0;
const LEFT: f32 = 16.0;
const RIGHT: f32 = 438.0;
const PAD: (f32, f32) = (50.0, 36.0);
/// The E's edges, down: a height that keeps its three bars and two gaps alike is chosen.
const E_EDGES: [f32; 6] = [0.0, 26.0, 37.0, 63.0, 74.0, 100.0];

/// How a glyph sits on the dots, and what of it is drawn: a symmetric one has its middle on the
/// grid as its width's parity has it, and is drawn on one side and mirrored (the O, the Y, the dot)
/// or turned half round (the Z), so it is true by construction, never by how a sample on its edge
/// happened to fall; the E has its left edge, where its stem is, on a dot's.
#[derive(Clone, Copy, PartialEq)]
enum Align {
    Mirror,
    Turn,
    Left,
}

/// The stroke every letter is drawn with: the O's ring, each stem and bar.
const STROKE: f32 = 26.0;

/// A glyph of the master: its shape, and its box (left, top, right, bottom).
enum Shape {
    /// Centre, inner and outer radius.
    Ring((f32, f32), f32, f32),
    /// Centre, radius.
    Disc((f32, f32), f32),
    Polygon(&'static [(f32, f32)]),
}

const GLYPHS: [(Shape, [f32; 4], Align); 5] = [
    (Shape::Ring((66.0, 50.0), 24.0, 50.0), [16.0, 0.0, 116.0, 100.0], Align::Mirror),
    (
        Shape::Polygon(&[
            (112.0, 0.0),
            (143.0, 0.0),
            (160.0, 30.0),
            (177.0, 0.0),
            (208.0, 0.0),
            (173.0, 58.0),
            (173.0, 100.0),
            (147.0, 100.0),
            (147.0, 58.0),
        ]),
        [112.0, 0.0, 208.0, 100.0],
        Align::Mirror,
    ),
    (
        Shape::Polygon(&[
            (220.0, 0.0),
            (300.0, 0.0),
            (300.0, 26.0),
            (246.0, 26.0),
            (246.0, 37.0),
            (292.0, 37.0),
            (292.0, 63.0),
            (246.0, 63.0),
            (246.0, 74.0),
            (300.0, 74.0),
            (300.0, 100.0),
            (220.0, 100.0),
        ]),
        [220.0, 0.0, 300.0, 100.0],
        Align::Left,
    ),
    (
        Shape::Polygon(&[
            (312.0, 0.0),
            (396.0, 0.0),
            (396.0, 26.0),
            (350.0, 74.0),
            (396.0, 74.0),
            (396.0, 100.0),
            (312.0, 100.0),
            (312.0, 74.0),
            (358.0, 26.0),
            (312.0, 26.0),
        ]),
        [312.0, 0.0, 396.0, 100.0],
        Align::Turn,
    ),
    (Shape::Disc((423.0, 85.0), 15.0), [408.0, 70.0, 438.0, 100.0], Align::Mirror),
];

impl Shape {
    /// Whether the point (in the master's units) is in a ring or a disc; a polygon is looked at
    /// in dots, its corners snapped (`inside`).
    fn holds(&self, x: f32, y: f32) -> bool {
        match self {
            Shape::Ring((cx, cy), inner, outer) => (inner..=outer).contains(&&(x - cx).hypot(y - cy)),
            Shape::Disc((cx, cy), r) => (x - cx).hypot(y - cy) <= *r,
            Shape::Polygon(_) => false,
        }
    }
}

#[cfg(test)]
impl Shape {
    /// Whether the point (in the master's units) is in the shape, as drawn, unhinted.
    fn holds_any(&self, x: f32, y: f32) -> bool {
        match self {
            Shape::Polygon(corners) => inside(corners, x, y),
            _ => self.holds(x, y),
        }
    }
}

/// Whether a point is inside the polygon of `corners` (even-odd).
fn inside(corners: &[(f32, f32)], x: f32, y: f32) -> bool {
    let mut inside = false;
    for (i, &(x1, y1)) in corners.iter().enumerate() {
        let (x2, y2) = corners[(i + 1) % corners.len()];
        if (y1 > y) != (y2 > y) && x < x1 + (y - y1) * (x2 - x1) / (y2 - y1) {
            inside = !inside;
        }
    }
    inside
}

/// Samples a dot is looked at, across and down: covered more than half, it is the letter's.
const SAMPLES: usize = 8;

/// The slab's dots, `true` where it is bone: `columns` cells across at 2 dots each, rows of
/// `down` dots, the master scaled to the cell's shape and hinted. (Trying the places within a dot
/// the letters could start at gained at most 0.2 points of fidelity, at 40 columns only, for 60
/// times the work: they start centred.)
fn slab(columns: usize, cell: (f32, f32), down: usize) -> Vec<Vec<bool>> {
    let scale = Scale::new(columns, cell, down);
    scale.hinted(scale.offset)
}

/// The master at a banner's scale: its size in dots, the letters' height and where they stand,
/// the scale across and down, and where the letters start when centred.
struct Scale {
    width: usize,
    height: usize,
    cap: usize,
    top: usize,
    kx: f32,
    ky: f32,
    offset: f32,
}

impl Scale {
    fn new(columns: usize, cell: (f32, f32), down: usize) -> Scale {
        let (dot_w, dot_h) = (cell.0 / 2.0, cell.1 / down as f32);
        // Screen units a master unit, from the width; the slab's height follows, to a row.
        let unit = columns as f32 * cell.0 / (RIGHT - LEFT + 2.0 * PAD.0);
        let rows = ((CAP + 2.0 * PAD.1) * unit / cell.1).round().max(1.0) as usize;
        let (width, height) = (columns * 2, rows * down);
        // The letters' height in dots: the nearest that keeps the E's bars and gaps alike.
        let true_cap = CAP * unit / dot_h;
        let even = |cap: usize| {
            let edge: Vec<i64> = E_EDGES.iter().map(|y| (y * cap as f32 / CAP).round() as i64).collect();
            let span = |i: usize| edge[i + 1] - edge[i];
            span(0) == span(2) && span(2) == span(4) && span(1) == span(3)
        };
        let near = true_cap.floor() as usize;
        let mut candidates: Vec<usize> = (near.saturating_sub(1)..=near + 2).filter(|cap| *cap >= 4).collect();
        candidates.sort_by(|a, b| {
            (!even(*a), (*a as f32 - true_cap).abs()).partial_cmp(&(!even(*b), (*b as f32 - true_cap).abs())).unwrap()
        });
        let cap = candidates[0];
        let ky = cap as f32 / CAP;
        // Across, a stroke a whole number of dots, as near the same scale on screen as down.
        let kx = (STROKE * ky * dot_h / dot_w).round().max(1.0) / STROKE;
        let top = height.saturating_sub(cap) / 2;
        let offset = (width as f32 - (RIGHT - LEFT) * kx) / 2.0 - LEFT * kx;
        Scale { width, height, cap, top, kx, ky, offset }
    }

    /// The slab, the letters starting at `offset` dots across, hinted onto the grid.
    fn hinted(&self, offset: f32) -> Vec<Vec<bool>> {
        let Scale { width, height, cap, top, kx, ky, .. } = *self;
        // A length of `dots` is centred on a dot's edge when it is even, on its middle when odd.
        let centred = |middle: f32, dots: f32| {
            if dots.round() as i64 % 2 == 0 { middle.round() } else { middle.floor() + 0.5 }
        };
        let mut slab = vec![vec![true; width]; height];
        for (shape, [x0, y0, x1, y1], align) in &GLYPHS {
            // Where it falls at this scale, then moved less than a dot onto the grid: never scaled
            // alone, so a stroke is as many dots in every glyph.
            let (wide, tall) = ((x1 - x0) * kx, (y1 - y0) * ky);
            let left = match align {
                Align::Left => (x0 * kx + offset).round(),
                Align::Mirror | Align::Turn => centred((x0 + x1) / 2.0 * kx + offset, wide) - wide / 2.0,
            };
            let baseline = (top + cap) as f32;
            let upper = match *y1 == CAP && *y0 == 0.0 {
                true => top as f32,
                // The dot: its own middle on the grid, standing on the baseline.
                false => centred(baseline - tall / 2.0, tall) - tall / 2.0,
            };
            // In dots: a polygon's corners on the grid, so its straight edges run along the dots and
            // no corner is dropped; a ring or a disc as it is, its middle placed on the grid above.
            let to_dots = |(x, y): (f32, f32)| (left + (x - x0) * kx, upper + (y - y0) * ky);
            let snapped: Vec<(f32, f32)> = match shape {
                Shape::Polygon(corners) => {
                    corners.iter().map(|corner| to_dots(*corner)).map(|(x, y)| (x.round(), y.round())).collect()
                }
                _ => Vec::new(),
            };
            let holds = |x: f32, y: f32| match shape {
                Shape::Polygon(_) => inside(&snapped, x, y),
                _ => shape.holds(x0 + (x - left) / kx, y0 + (y - upper) / ky),
            };
            let (first_x, first_y) = (left.floor().max(0.0) as usize, upper.floor().max(0.0) as usize);
            let (end_x, end_y) =
                (((left + wide).ceil() as usize + 1).min(width), ((upper + tall).ceil() as usize + 1).min(height));
            // Its middle, in dots: a dot `x` mirrors onto `2 * middle - 1 - x`.
            let (middle_x, middle_y) = (left + wide / 2.0, upper + tall / 2.0);
            let mirror = |x: usize, middle: f32| (2.0 * middle - 1.0 - x as f32).round() as usize;
            for (y, row) in slab.iter_mut().enumerate().take(end_y).skip(first_y) {
                for (x, dot) in row.iter_mut().enumerate().take(end_x).skip(first_x) {
                    let centre = (x as f32 + 0.5, y as f32 + 0.5);
                    // Drawn on one side; the other is that side mirrored or turned.
                    let (from_x, from_y) = match align {
                        Align::Mirror if centre.0 > middle_x => (mirror(x, middle_x), y),
                        Align::Turn if centre.1 > middle_y || (centre.1 == middle_y && centre.0 > middle_x) => {
                            (mirror(x, middle_x), mirror(y, middle_y))
                        }
                        _ => (x, y),
                    };
                    let mut covered = 0;
                    for i in 0..SAMPLES {
                        for j in 0..SAMPLES {
                            let (u, v) = ((i as f32 + 0.5) / SAMPLES as f32, (j as f32 + 0.5) / SAMPLES as f32);
                            covered += usize::from(holds(from_x as f32 + u, from_y as f32 + v));
                        }
                    }
                    if covered * 2 > SAMPLES * SAMPLES {
                        *dot = false;
                    }
                }
            }
        }
        slab
    }

    /// How far `slab` is from the master drawn unhinted with its letters starting at `offset`:
    /// each letter dot the master leaves uncovered, each slab dot it covers, in dots.
    #[cfg(test)]
    fn off_master(&self, slab: &[Vec<bool>], offset: f32) -> f32 {
        let master = self.master(offset);
        let mut off = 0.0;
        for (row, covered) in slab.iter().zip(&master) {
            for (bone, cover) in row.iter().zip(covered) {
                off += if *bone { *cover } else { 1.0 - cover };
            }
        }
        off
    }

    /// How much of each dot the master's letters cover, unhinted, starting at `offset`.
    #[cfg(test)]
    fn master(&self, offset: f32) -> Vec<Vec<f32>> {
        let Scale { width, height, top, kx, ky, .. } = *self;
        let n = (SAMPLES * SAMPLES) as f32;
        (0..height)
            .map(|y| {
                (0..width)
                    .map(|x| {
                        let mut covered = 0;
                        for i in 0..SAMPLES {
                            for j in 0..SAMPLES {
                                let (u, v) = ((i as f32 + 0.5) / SAMPLES as f32, (j as f32 + 0.5) / SAMPLES as f32);
                                let (mx, my) = ((x as f32 + u - offset) / kx, (y as f32 + v - top as f32) / ky);
                                covered += usize::from(GLYPHS.iter().any(|(shape, _, _)| shape.holds_any(mx, my)));
                            }
                        }
                        covered as f32 / n
                    })
                    .collect()
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// oyez's cell: 12 px text, 7.2 wide, on 20 px rows.
    const OYEZ: (f32, f32) = (7.2, 20.0);
    /// Another terminal's: 14 px text on rows 1.2 times it.
    const ELSEWHERE: (f32, f32) = (8.4, 17.0);

    /// The banner's dots, `true` where the slab is: 2 across a cell, and 4 or 2 down.
    fn dots_of(lines: &[String], dots: Dots) -> Vec<Vec<bool>> {
        let down = if dots == Dots::Octants { 4 } else { 2 };
        let mut grid = Vec::new();
        for line in lines {
            let cells: Vec<u8> = line.chars().map(|c| crate::blocks::dots(c).expect("a block")).collect();
            for row in 0..4 {
                if down == 2 && row % 2 == 1 {
                    continue;
                }
                grid.push(
                    cells
                        .iter()
                        .flat_map(|dots| [dots >> (row * 2) & 1 != 0, dots >> (row * 2 + 1) & 1 != 0])
                        .collect(),
                );
            }
        }
        grid
    }

    /// The letters' dots, each glyph its own: left to right, as (row, column) sets.
    fn glyphs(grid: &[Vec<bool>]) -> Vec<std::collections::BTreeSet<(usize, usize)>> {
        let (h, w) = (grid.len(), grid[0].len());
        let mut seen = vec![vec![false; w]; h];
        let mut found = Vec::new();
        for x in 0..w {
            for y in 0..h {
                if grid[y][x] || seen[y][x] {
                    continue;
                }
                let (mut glyph, mut todo) = (std::collections::BTreeSet::new(), vec![(y, x)]);
                while let Some((y, x)) = todo.pop() {
                    if y >= h || x >= w || grid[y][x] || seen[y][x] {
                        continue;
                    }
                    seen[y][x] = true;
                    glyph.insert((y, x));
                    todo.extend([(y + 1, x), (y.wrapping_sub(1), x), (y, x + 1), (y, x.wrapping_sub(1))]);
                }
                found.push(glyph);
            }
        }
        found
    }

    /// The same set mirrored across its own middle column.
    fn mirrored(glyph: &std::collections::BTreeSet<(usize, usize)>) -> bool {
        let (left, right) = (glyph.iter().map(|d| d.1).min().unwrap(), glyph.iter().map(|d| d.1).max().unwrap());
        glyph.iter().all(|(y, x)| glyph.contains(&(*y, left + right - x)))
    }

    #[test]
    fn every_row_is_its_columns_and_the_slab_is_whole_around_the_letters() {
        for (columns, cell, dots) in
            [(80, OYEZ, Dots::Octants), (40, OYEZ, Dots::Octants), (80, ELSEWHERE, Dots::Quadrants)]
        {
            let lines = draw(columns, cell, dots);
            assert!(lines.len() >= 4, "{columns}: {lines:?}");
            assert!(lines.iter().all(|line| line.chars().count() == columns), "{columns} columns");
            let full = |line: &String| line.chars().all(|c| c == '\u{2588}');
            assert!(full(&lines[0]) && full(lines.last().unwrap()), "the slab above and below");
            assert!(lines.iter().all(|line| line.starts_with('\u{2588}') && line.ends_with('\u{2588}')), "and beside");
        }
    }

    #[test]
    fn the_box_keeps_the_master_s_proportion_in_any_cell() {
        // The master is 522 by 172: its height is that share of its width, to a row.
        for (cell, rows) in [(OYEZ, 9), (ELSEWHERE, 13)] {
            assert_eq!(draw(80, cell, Dots::Octants).len(), rows, "{cell:?}");
        }
        assert_eq!(draw(80, ELSEWHERE, Dots::Quadrants).len(), 13, "however finely it is split");
    }

    #[test]
    fn the_letters_are_the_wordmark_hinted() {
        for (columns, cell, dots) in [(80, OYEZ, Dots::Octants), (80, ELSEWHERE, Dots::Quadrants)] {
            let said = format!("{columns} columns, {dots:?}");
            let grid = dots_of(&draw(columns, cell, dots), dots);
            let glyphs = glyphs(&grid);
            let [o, y, e, z, dot] = &glyphs[..] else { panic!("{said}: O, Y, E, Z and the dot, {}", glyphs.len()) };
            assert!(mirrored(o) && mirrored(y), "{said}: the O and the Y are mirror-true");
            let (top, bottom) = (z.iter().map(|d| d.0).min().unwrap(), z.iter().map(|d| d.0).max().unwrap());
            let (left, right) = (z.iter().map(|d| d.1).min().unwrap(), z.iter().map(|d| d.1).max().unwrap());
            assert!(
                z.iter().all(|(y, x)| z.contains(&(top + bottom - y, left + right - x))),
                "{said}: the Z turns on itself"
            );
            // The E down a column through its middle bar: three bars and two gaps, each alike.
            let (e_left, e_right) = (e.iter().map(|d| d.1).min().unwrap(), e.iter().map(|d| d.1).max().unwrap());
            let column = e_left + (e_right - e_left) * 6 / 10;
            let down: Vec<bool> = (0..grid.len()).map(|row| e.contains(&(row, column))).collect();
            let mut runs: Vec<(bool, usize)> = Vec::new();
            for on in down {
                match runs.last_mut() {
                    Some((was, n)) if *was == on => *n += 1,
                    _ => runs.push((on, 1)),
                }
            }
            let bars: Vec<usize> = runs.iter().filter(|r| r.0).map(|r| r.1).collect();
            let gaps: Vec<usize> = runs.iter().skip_while(|r| !r.0).filter(|r| !r.0).map(|r| r.1).take(2).collect();
            assert!(bars.len() == 3 && bars.iter().all(|b| *b == bars[0]), "{said}: the E's bars {bars:?}");
            assert!(gaps.len() == 2 && gaps[0] == gaps[1], "{said}: and its gaps {gaps:?}");
            // A stroke is as many dots wherever it is: the E's stem, the Y's, the O's side.
            // The dots from a glyph's left edge on `row` to its first gap.
            let across = |glyph: &std::collections::BTreeSet<(usize, usize)>, row: usize| {
                let start = glyph.iter().filter(|d| d.0 == row).map(|d| d.1).min().unwrap();
                (start..).take_while(|x| glyph.contains(&(row, *x))).count()
            };
            let gap_row =
                (0..grid.len()).find(|row| e.contains(&(*row, e_left)) && !e.contains(&(*row, column))).unwrap();
            let y_foot = y.iter().map(|d| d.0).max().unwrap();
            let o_middle = (o.iter().map(|d| d.0).min().unwrap() + o.iter().map(|d| d.0).max().unwrap()) / 2;
            let stems = [across(e, gap_row), across(y, y_foot), across(o, o_middle)];
            assert!(stems.iter().all(|n| (*n as i64 - stems[0] as i64).abs() <= 1), "{said}: stems {stems:?}");
            assert_eq!(stems[0], stems[1], "{said}: the E's stem is the Y's");
            // The dot is round on screen: as wide as tall, to a dot.
            let (dot_w, dot_h) = (cell.0 / 2.0, cell.1 / if dots == Dots::Octants { 4.0 } else { 2.0 });
            let wide =
                (dot.iter().map(|d| d.1).max().unwrap() - dot.iter().map(|d| d.1).min().unwrap() + 1) as f32 * dot_w;
            let tall =
                (dot.iter().map(|d| d.0).max().unwrap() - dot.iter().map(|d| d.0).min().unwrap() + 1) as f32 * dot_h;
            assert!((wide - tall).abs() <= dot_w.max(dot_h), "{said}: the dot {wide} by {tall}");
        }
    }

    #[test]
    fn straight_edges_run_along_the_dots_with_no_corner_dropped() {
        for (columns, cell, dots) in
            [(80, OYEZ, Dots::Octants), (80, ELSEWHERE, Dots::Quadrants), (40, OYEZ, Dots::Octants)]
        {
            let grid = dots_of(&draw(columns, cell, dots), dots);
            let glyphs = glyphs(&grid);
            let e = &glyphs[2];
            // The E's top bar: from its top row down to its first gap, every row as wide.
            let top = e.iter().map(|d| d.0).min().unwrap();
            let width = |row: usize| e.iter().filter(|d| d.0 == row).count();
            let bar: Vec<usize> = (top..).take_while(|row| width(*row) > width(top) / 2).map(width).collect();
            assert!(bar.iter().all(|w| *w == bar[0]), "{columns} {dots:?}: the E's top bar is a rectangle {bar:?}");
            // So is the Z's top bar, above where its diagonal starts.
            let z = &glyphs[3];
            let z_top = z.iter().map(|d| d.0).min().unwrap();
            let z_width = |row: usize| z.iter().filter(|d| d.0 == row).count();
            assert_eq!(z_width(z_top), z_width(z_top + 1), "{columns} {dots:?}: the Z's top bar");
        }
    }

    fn terminal(columns: usize) -> Terminal {
        Terminal { columns, term: Some("xterm-256color".into()), ..Terminal::default() }
    }

    #[test]
    fn help_opens_with_the_box_its_headline_and_its_close() {
        let lines = header(&terminal(100), "0.1.0");
        let (box_rows, rest) = lines.split_at(lines.len() - 3);
        assert!(box_rows.iter().all(|row| row.chars().count() == 80), "80 wide however wide the terminal");
        assert_eq!(box_rows.len(), draw(80, (1.0, 2.0), Dots::Quadrants).len(), "a cell twice as tall, unsaid");
        let headline = format!("\u{1b}[1mNEVER LEAVE AN AGENT WAITING.{}0.1.0\u{1b}[0m", " ".repeat(80 - 29 - 5));
        assert_eq!(rest, [headline, "Your agents work. You decide.".to_string(), String::new()]);
    }

    #[test]
    fn it_is_drawn_for_the_cell_and_finest_in_oyez() {
        let oyez = Terminal { cell: Some(OYEZ), program: Some("oyez".into()), ..terminal(80) };
        let lines = header(&oyez, "0.1.0");
        assert_eq!(lines[..lines.len() - 3], draw(80, OYEZ, Dots::Octants)[..], "octants: oyez draws them");
        let ghostty = Terminal { cell: Some(ELSEWHERE), program: Some("ghostty".into()), ..terminal(80) };
        let lines = header(&ghostty, "0.1.0");
        assert_eq!(lines[..lines.len() - 3], draw(80, ELSEWHERE, Dots::Quadrants)[..], "quadrants anywhere else");
    }

    #[test]
    fn narrower_it_is_smaller_then_words_and_bone_only_in_true_colour() {
        let lines = header(&terminal(60), "0.1.0");
        assert!(lines[0].chars().count() == 40, "the 40-column box");
        assert!(lines.iter().any(|line| line == "\u{1b}[1mNEVER LEAVE AN AGENT WAITING.\u{1b}[0m"), "no version at 80");
        assert_eq!(header(&terminal(30), "0.1.0")[0], "\u{1b}[7m\u{1b}[1m OYEZ. \u{1b}[0m 0.1.0");
        let dumb = Terminal { term: Some("dumb".into()), ..terminal(80) };
        assert_eq!(header(&dumb, "0.1.0"), ["OYEZ. 0.1.0"]);
        let bone = "\u{1b}[38;2;236;232;223m";
        assert!(!header(&terminal(80), "0.1.0")[0].contains(bone), "its own text colour");
        let true_colour = Terminal { colour: Some("truecolor".into()), ..terminal(80) };
        let lines = header(&true_colour, "0.1.0");
        assert!(lines[0].starts_with(bone) && lines[0].ends_with("\u{1b}[0m"), "bone: {:?}", lines[0]);
    }

    #[test]
    fn the_brand_s_text_masters_are_the_box_oyez_draws() {
        // For the README and anywhere a cell's shape is unknown: quadrants, a cell twice as tall.
        let master = |text: &str| text.lines().map(String::from).collect::<Vec<_>>();
        assert_eq!(
            master(include_str!("../../../brand/oyez/assets/Terminal/banner-80.txt")),
            draw(80, (1.0, 2.0), Dots::Quadrants)
        );
        assert_eq!(
            master(include_str!("../../../brand/oyez/assets/Terminal/banner-40.txt")),
            draw(40, (1.0, 2.0), Dots::Quadrants)
        );
    }

    #[test]
    fn it_is_within_two_thirds_of_a_point_of_the_closest_any_drawing_comes() {
        // The master's letters over the dots, unhinted, at the banner's scale: no drawing in these
        // dots can be off by less than each dot's smaller share. Hinting (equal strokes, true
        // symmetry, no corner dropped) costs 0.45 or 0.63 points of the letters' area in every
        // cell oyez's text sizes make, 8 to 32 px (12 December 2026); more is a regression.
        let oyez = |size: f32| (size * 0.6, (size * 1.7).round());
        let cells = [(oyez(8.0), 4), (oyez(12.0), 4), (oyez(14.0), 4), (oyez(32.0), 4), (ELSEWHERE, 2)];
        for (cell, down) in cells {
            let scale = Scale::new(80, cell, down);
            let master = scale.master(scale.offset);
            let ink: f32 = master.iter().flatten().sum();
            let closest: f32 = master.iter().flatten().map(|c| c.min(1.0 - c)).sum();
            let off = scale.off_master(&slab(80, cell, down), scale.offset);
            let (off, closest) = (100.0 * off / ink, 100.0 * closest / ink);
            assert!(off - closest <= 0.65, "{cell:?}: {off:.2}% off, the closest {closest:.2}%");
        }
    }

    #[test]
    fn only_quadrants_where_octants_are_not_wanted() {
        let quadrants: Vec<char> = (0..16).map(crate::blocks::quadrant).collect();
        let lines = draw(80, ELSEWHERE, Dots::Quadrants);
        assert!(lines.iter().flat_map(|line| line.chars()).all(|c| quadrants.contains(&c)), "{lines:?}");
    }
}

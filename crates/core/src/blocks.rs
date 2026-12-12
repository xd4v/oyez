//! Block characters as dots: a cell split into 2 dots across and 4 down, and the character that
//! fills each pattern of them (Unicode 16's octants, and the halves, quadrants and quarters that
//! were there before). What the banner writes (`crate::banner`) and a pane draws (`drawn`).
//!
//! A pattern is a byte, its bits the dots row by row from the top, left then right: bit 0 the
//! top left, bit 1 the top right, bit 7 the bottom right.

/// The first octant (`BLOCK OCTANT-3`): the octants are every pattern in rising order but those
/// Unicode had already, `ALREADY`.
const FIRST_OCTANT: u32 = 0x1CD00;

/// The patterns Unicode encoded before the octants, and their characters.
const ALREADY: [(u8, char); 26] = [
    (0, ' '),
    (1, '\u{1CEA8}'),
    (2, '\u{1CEAB}'),
    (3, '\u{1FB82}'),
    (5, '\u{2598}'),
    (10, '\u{259D}'),
    (15, '\u{2580}'),
    (20, '\u{1FBE6}'),
    (40, '\u{1FBE7}'),
    (63, '\u{1FB85}'),
    (64, '\u{1CEA3}'),
    (80, '\u{2596}'),
    (85, '\u{258C}'),
    (90, '\u{259E}'),
    (95, '\u{259B}'),
    (128, '\u{1CEA0}'),
    (160, '\u{2597}'),
    (165, '\u{259A}'),
    (170, '\u{2590}'),
    (175, '\u{259C}'),
    (192, '\u{2582}'),
    (240, '\u{2584}'),
    (245, '\u{2599}'),
    (250, '\u{259F}'),
    (252, '\u{2586}'),
    (255, '\u{2588}'),
];

/// The character that fills `dots`.
pub fn octant(dots: u8) -> char {
    if let Some((_, c)) = ALREADY.iter().find(|(pattern, _)| *pattern == dots) {
        return *c;
    }
    let before = ALREADY.iter().filter(|(pattern, _)| *pattern < dots).count() as u32;
    char::from_u32(FIRST_OCTANT + u32::from(dots) - before).unwrap_or(' ')
}

/// The dots `c` fills, if it is one of the 256 characters `octant` gives. Asked of every cell a
/// pane draws: any other character is told at once, before `ALREADY` is looked through.
pub fn dots(c: char) -> Option<u8> {
    if (c as u32) < FIRST_OCTANT && !below_octants(c) {
        return None;
    }
    if let Some((pattern, _)) = ALREADY.iter().find(|(_, already)| *already == c) {
        return Some(*pattern);
    }
    let nth = (c as u32).checked_sub(FIRST_OCTANT)?;
    OCTANTS.get(nth as usize).copied()
}

/// The characters of `ALREADY` before the octants: a space and the block elements.
fn below_octants(c: char) -> bool {
    c == ' ' || ('\u{2580}'..='\u{259f}').contains(&c)
}

/// The octants' patterns, in their order: every pattern not in `ALREADY`, rising.
const OCTANTS: [u8; 256 - ALREADY.len()] = {
    let mut octants = [0u8; 256 - ALREADY.len()];
    let (mut pattern, mut at, mut skip) = (0usize, 0usize, 0usize);
    while pattern < 256 {
        if skip < ALREADY.len() && ALREADY[skip].0 as usize == pattern {
            skip += 1;
        } else {
            octants[at] = pattern as u8;
            at += 1;
        }
        pattern += 1;
    }
    octants
};

/// The character that fills the quarters `quarters` (bit 0 upper left, 1 upper right, 2 lower
/// left, 3 lower right): for a cell whose dots are 2 by 2.
pub fn quadrant(quarters: u8) -> char {
    // Each quarter is two dots of a column, one above the other.
    let quarter = |bit: u8, dots: u8| if quarters & bit != 0 { dots } else { 0 };
    octant(quarter(1, 0b0000_0101) | quarter(2, 0b0000_1010) | quarter(4, 0b0101_0000) | quarter(8, 0b1010_0000))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The dots of `BLOCK OCTANT-<digits>`, its digits the dots 1 to 8 row by row.
    fn named(digits: &str) -> u8 {
        digits.bytes().map(|d| 1 << (d - b'1')).fold(0, |all, dot| all | dot)
    }

    #[test]
    fn what_came_before_the_octants_is_a_space_or_a_block_element() {
        // `dots` tells every other character below them at once, unlooked for.
        for (pattern, c) in ALREADY {
            assert!(c as u32 >= FIRST_OCTANT || below_octants(c), "{c:?} ({pattern}) would never be found");
            assert_eq!(dots(c), Some(pattern));
        }
        assert_eq!(dots('a'), None);
        assert_eq!(dots('\u{2713}'), None);
    }

    #[test]
    fn an_octant_is_the_character_unicode_names_for_its_dots() {
        assert_eq!(octant(named("3")), '\u{1CD00}', "BLOCK OCTANT-3, the first");
        assert_eq!(octant(named("23")), '\u{1CD01}', "BLOCK OCTANT-23");
        assert_eq!(octant(named("2345678")), '\u{1CDE5}', "BLOCK OCTANT-2345678, the last");
        assert_eq!(octant(named("1357")), '\u{258C}', "the left half, there before");
        assert_eq!(octant(named("1234")), '\u{2580}', "the upper half");
        assert_eq!(octant(named("5678")), '\u{2584}', "the lower half");
        assert_eq!(octant(named("12345678")), '\u{2588}', "the whole block");
        assert_eq!(octant(0), ' ', "none: a space");
    }

    #[test]
    fn every_pattern_has_its_own_character_and_reads_back() {
        let mut seen = std::collections::BTreeSet::new();
        for pattern in 0..=255u8 {
            let c = octant(pattern);
            assert!(seen.insert(c), "{pattern}: {c:?} twice");
            assert_eq!(dots(c), Some(pattern), "{c:?}");
        }
        assert_eq!(dots('a'), None);
        assert_eq!(dots('\u{2581}'), None, "an eighth is no pattern of dots");
    }

    #[test]
    fn a_quadrant_is_its_two_by_two_block() {
        assert_eq!(quadrant(0b0001), '\u{2598}', "upper left");
        assert_eq!(quadrant(0b0110), '\u{259E}', "upper right and lower left");
        assert_eq!(quadrant(0b1101), '\u{2599}', "all but the upper right");
        assert_eq!(quadrant(0b0011), '\u{2580}');
        assert_eq!(quadrant(0b1111), '\u{2588}');
        assert_eq!(quadrant(0), ' ');
    }
}

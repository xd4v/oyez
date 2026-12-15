//! Words the app and `oyez` say, made one way everywhere.

/// A message a person or an agent reads (decisions.md §16 "Messages"): `format!`, marked so
/// `docs/messages.md` lists it, and a test holds the two together.
#[macro_export]
macro_rules! say {
    ($($words:tt)+) => {
        ::std::format!($($words)+)
    };
}

/// A count and its noun, the noun plural but for one: `1 task`, `3 tasks`, `0 changes`. Every
/// noun counted so far takes an `s`.
pub fn count<N: std::fmt::Display + PartialEq + From<u8>>(count: N, noun: &str) -> String {
    if count == N::from(1) { format!("1 {noun}") } else { format!("{count} {noun}s") }
}

/// Words from outside (a hook, an agent, a program's output) as the screen may show them: each
/// control character a space, so nothing breaks a line or moves the cursor, and the marks that
/// turn text's direction around dropped, so nothing reads as other words than it is.
pub fn shown(text: &str) -> String {
    text.chars()
        .filter(|c| !is_direction_mark(*c))
        .map(|c| if c.is_control() || c == '\u{2028}' || c == '\u{2029}' { ' ' } else { c })
        .collect()
}

/// Unicode's marks and overrides of writing direction.
fn is_direction_mark(c: char) -> bool {
    matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{200e}' | '\u{200f}' | '\u{061c}')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_count_says_its_noun_plural_but_for_one() {
        assert_eq!(count(1, "task"), "1 task");
        assert_eq!(count(3, "task"), "3 tasks");
        assert_eq!(count(0, "change"), "0 changes");
        assert_eq!(count(1_u64, "commit"), "1 commit", "whatever kind of number counts them");
    }

    #[test]
    fn words_shown_keep_their_letters_and_lose_what_moves_or_turns_them() {
        assert_eq!(
            shown("cargo test \u{2713} \u{e9}t\u{e9} \u{5e9}\u{5dc}\u{5d5}\u{5dd}"),
            "cargo test \u{2713} \u{e9}t\u{e9} \u{5e9}\u{5dc}\u{5d5}\u{5dd}"
        );
        assert_eq!(shown("a\u{2028}b\u{2029}c\u{85}d\u{7f}e"), "a b c d e", "every line break and control a space");
        assert_eq!(shown("\u{200e}a\u{200f}b\u{61c}c\u{202a}d\u{2069}"), "abcd", "direction marks gone");
    }
}

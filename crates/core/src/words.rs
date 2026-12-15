//! Words the app and `oyez` say, made one way everywhere.

/// What needs you, said (decisions.md §16 "Messages"): what happened and what to do, in a
/// sentence or two; the folder it names, ⌘-click away where it shows; what a tool printed, behind
/// `show output` on screen, after the words in a terminal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trouble {
    pub words: String,
    /// The folder the words name by its name.
    pub folder: Option<std::path::PathBuf>,
    /// What a tool printed (git, a hook), as it printed it.
    pub output: Option<String>,
}

/// The most of what a tool printed a trouble keeps, in bytes: its end, where it says why.
pub const PRINTED_MOST: usize = 64 * 1024;

impl Trouble {
    pub fn new(words: impl Into<String>) -> Trouble {
        Trouble { words: words.into(), folder: None, output: None }
    }

    /// About `folder`, named in its words by its name.
    pub fn at(self, folder: impl Into<std::path::PathBuf>) -> Trouble {
        Trouble { folder: Some(folder.into()), ..self }
    }

    /// A trouble as `to_string` says it, read back: its first line the words, the lines after what
    /// the tool printed.
    pub fn read(said: &str) -> Trouble {
        let (words, printed) = said.split_once('\n').unwrap_or((said, ""));
        let printed: Vec<&str> = printed.lines().map(|line| line.strip_prefix("  ").unwrap_or(line)).collect();
        Trouble::new(words).printed(printed.join("\n"))
    }

    /// With what a tool printed: nothing when it printed nothing.
    pub fn printed(self, output: impl Into<String>) -> Trouble {
        let mut output = output.into();
        // Past the bound, its last whole lines: a tool says why at its end.
        if output.len() > PRINTED_MOST {
            let mut from = output.len() - PRINTED_MOST;
            while !output.is_char_boundary(from) {
                from += 1;
            }
            let from = output[from..].find('\n').map_or(from, |at| from + at + 1);
            output.drain(..from);
        }
        Trouble { output: (!output.trim().is_empty()).then_some(output), ..self }
    }
}

/// In a terminal: the words, then what the tool printed, each of its lines indented.
impl std::fmt::Display for Trouble {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.words)?;
        for line in self.output.iter().flat_map(|output| output.trim_end().lines()) {
            write!(f, "\n  {line}")?;
        }
        Ok(())
    }
}

/// A folder or file as a message names it: by its name (`skills`), its path a ⌘-click or a
/// `copy output` away; a path with no name (`/`), whole.
pub fn named(path: &std::path::Path) -> String {
    path.file_name().map_or_else(|| path.to_string_lossy().into_owned(), |name| name.to_string_lossy().into_owned())
}

/// A repo as a message names it: `owner/name`, its host left out (`github.com/acme/skills` is
/// `acme/skills`); a name with no host, as it is.
pub fn repo(repo: &str) -> &str {
    match repo.split_once('/') {
        Some((host, path)) if host.contains('.') && path.contains('/') => path,
        _ => repo,
    }
}

/// Why the disk said no, in plain words: what a person can do something about (the disk full,
/// not allowed there), else what the system said, without its number.
pub fn disk(e: &std::io::Error) -> String {
    use std::io::ErrorKind;
    match e.kind() {
        ErrorKind::StorageFull => say!("the disk is full"),
        ErrorKind::PermissionDenied => say!("oyez is not allowed to write there"),
        ErrorKind::ReadOnlyFilesystem => say!("the disk is read-only"),
        _ => {
            let said = e.to_string();
            match said.rfind(" (os error ") {
                Some(number) => said[..number].to_string(),
                None => said,
            }
        }
    }
}

/// Why the disk would not give a file, in plain words: as `disk`, for a read.
pub fn unread(e: &std::io::Error) -> String {
    match e.kind() {
        std::io::ErrorKind::PermissionDenied => say!("oyez is not allowed to read it"),
        std::io::ErrorKind::NotFound => say!("it is not there"),
        _ => disk(e),
    }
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
    fn a_trouble_in_a_terminal_says_its_words_then_what_the_tool_printed() {
        let trouble = Trouble::new("This task's copy of acme/api could not be made.")
            .printed("fatal: a branch named 'x' already exists\nhint: try again\n");
        assert_eq!(
            trouble.to_string(),
            "This task's copy of acme/api could not be made.\n  fatal: a branch named 'x' already exists\n  hint: try again"
        );
        assert_eq!(Trouble::new("Said.").printed("  \n").output, None, "nothing printed, nothing to show");
    }

    #[test]
    fn what_a_tool_printed_is_kept_to_its_end() {
        let long: String = (0..20_000).map(|n| format!("line {n}\n")).collect();
        let kept = Trouble::new("Said.").printed(long).output.unwrap();
        assert!(kept.len() <= PRINTED_MOST, "{}", kept.len());
        assert!(
            kept.starts_with("line ") && kept.ends_with("line 19999\n"),
            "whole lines, the last ones: why is there"
        );
    }

    #[test]
    fn a_trouble_said_in_a_terminal_reads_back_as_it_was() {
        let trouble = Trouble::new("acme/api could not be cloned.").printed("fatal: repository not found\nhint: x");
        assert_eq!(Trouble::read(&trouble.to_string()), trouble);
        assert_eq!(Trouble::read("Said, and nothing printed."), Trouble::new("Said, and nothing printed."));
    }

    #[test]
    fn a_folder_is_named_by_its_name() {
        assert_eq!(named(std::path::Path::new("/Users/me/vault/work/core/fix/skills")), "skills");
        assert_eq!(named(std::path::Path::new("/")), "/", "no name: whole");
    }

    #[test]
    fn a_repo_is_named_by_its_owner_and_name() {
        assert_eq!(repo("github.com/acme/skills"), "acme/skills");
        assert_eq!(repo("gitlab.com/group/sub/api"), "group/sub/api", "a group's path whole");
        assert_eq!(repo("acme/skills"), "acme/skills");
        assert_eq!(repo("/some/path"), "/some/path", "no host: as written");
    }

    #[test]
    fn the_disk_s_no_is_said_plainly() {
        use std::io::{Error, ErrorKind};
        assert_eq!(disk(&Error::from(ErrorKind::StorageFull)), "the disk is full");
        assert_eq!(disk(&Error::from(ErrorKind::PermissionDenied)), "oyez is not allowed to write there");
        assert_eq!(disk(&Error::from(ErrorKind::ReadOnlyFilesystem)), "the disk is read-only");
        assert_eq!(disk(&Error::from_raw_os_error(5)), "Input/output error", "the system's words, its number gone");
    }

    #[test]
    fn the_disk_s_no_to_a_read_is_said_plainly() {
        use std::io::{Error, ErrorKind};
        assert_eq!(unread(&Error::from(ErrorKind::PermissionDenied)), "oyez is not allowed to read it");
        assert_eq!(unread(&Error::from(ErrorKind::NotFound)), "it is not there");
        assert_eq!(unread(&Error::from_raw_os_error(24)), "Too many open files", "the system's words, its number gone");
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

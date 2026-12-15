//! The catalog of what oyez says (decisions.md §16 "Messages"): every message a person or an agent
//! reads is written with `say!`, and `docs/messages.md` lists each, with an example, where it
//! shows and when. Read here, purely: the messages in a file's code, those in the catalog, and
//! the words no message may hold. `tests/messages.rs` holds the workspace to it; `cargo xtask
//! messages` says what the catalog lacks.

use std::path::{Path, PathBuf};

/// The crates whose words a person or an agent reads.
pub const SAID_IN: [&str; 5] = ["core", "app", "cli", "mcp", "terminal"];

/// The catalog, from the workspace's root.
pub const CATALOG: &str = "docs/messages.md";

/// A message as its code writes it: `say!`'s words, escapes read, and its line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Written {
    pub words: String,
    pub line: usize,
}

/// The messages `source` writes with `say!`, outside its tests (a file's last module, as the
/// workspace writes them) and its comments.
pub fn written(source: &str) -> Vec<Written> {
    let code = outside_tests(source);
    let mut said = Vec::new();
    let mut from = 0;
    while let Some(at) = code[from..].find("say!(").map(|at| from + at) {
        from = at + "say!(".len();
        let before = code[..at].chars().next_back();
        if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
            continue;
        }
        let line_start = code[..at].rfind('\n').map_or(0, |end| end + 1);
        if code[line_start..at].trim_start().starts_with("//") {
            continue;
        }
        if let Some(words) = literal(code[from..].trim_start()) {
            said.push(Written { words, line: code[..at].matches('\n').count() + 1 });
        }
    }
    said
}

/// `source` up to its tests: its first test module written in it (`mod tests {`), as the
/// workspace writes them last; one in a file of its own (`mod test_support;`) ends nothing.
fn outside_tests(source: &str) -> &str {
    let mut from = 0;
    while let Some(at) = source[from..].find("\n#[cfg(test)]\nmod ").map(|at| from + at) {
        let line = source[at + "\n#[cfg(test)]\n".len()..].lines().next().unwrap_or_default();
        if line.trim_end().ends_with('{') {
            return &source[..at];
        }
        from = at + 1;
    }
    source
}

/// The string literal `code` starts with, its escapes read: `"..."` or raw, `r#"..."#`.
fn literal(code: &str) -> Option<String> {
    if let Some(raw) = code.strip_prefix('r') {
        let hashes = raw.len() - raw.trim_start_matches('#').len();
        let body = raw[hashes..].strip_prefix('"')?;
        let end = format!("\"{}", "#".repeat(hashes));
        return Some(body[..body.find(&end)?].to_string());
    }
    let mut chars = code.strip_prefix('"')?.chars();
    let mut words = String::new();
    loop {
        match chars.next()? {
            '"' => return Some(words),
            '\\' => match chars.next()? {
                'n' => words.push('\n'),
                't' => words.push('\t'),
                'r' => words.push('\r'),
                '0' => words.push('\0'),
                'u' => {
                    let hex: String = chars.by_ref().skip(1).take_while(|c| *c != '}').collect();
                    words.push(char::from_u32(u32::from_str_radix(&hex, 16).ok()?)?);
                }
                // A line going on: its break and the next line's indent are not said.
                '\n' => {
                    let rest = chars.as_str().trim_start();
                    chars = rest.chars();
                }
                other => words.push(other),
            },
            c => words.push(c),
        }
    }
}

/// The messages the catalog lists: each item's words, as its code writes them (`- `the words``,
/// or `- `` `words` with backticks ``` when they hold one).
pub fn listed(catalog: &str) -> Vec<String> {
    let item = |line: &str| {
        let rest = line.strip_prefix("- `")?;
        match rest.strip_prefix("` ") {
            Some(doubled) => doubled.find(" ``").map(|end| doubled[..end].to_string()),
            None => rest.find('`').map(|end| rest[..end].to_string()),
        }
    };
    catalog.lines().filter_map(item).collect()
}

/// What `words` says that no message may: a mechanism, a log's words, a home folder written out.
pub fn unsayable(words: &str) -> Vec<&'static str> {
    let lower = words.to_lowercase();
    let said: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric()).collect();
    let word = |w: &str| said.iter().any(|said| *said == w || said.strip_suffix('s') == Some(w));
    let mut found = Vec::new();
    for phrase in ["worktree", "rev-parse", "left as it is", "failed to"] {
        if lower.contains(phrase) {
            found.push(phrase);
        }
    }
    found.extend(["error", "unexpected", "invalid"].into_iter().filter(|w| word(w)));
    if lower.contains("/users/") || lower.contains("/home/") {
        found.push("a home folder written out");
    }
    found
}

/// Where words become a message: an error's reason, a trouble the status bar says, an answer
/// refused to an agent, a usage line. Words handed straight to one are a message not marked.
pub const SINKS: [&str; 16] = [
    "Err(",
    "failed(",
    "bad.push(",
    "map_err(",
    "ok_or(",
    "ok_or_else(",
    "errors.push(",
    "trouble = ",
    "Refusal::",
    "Usage(",
    "Invalid(",
    "Unverified(",
    "failed: ",
    ".say(",
    "notes.push(",
    "Error::other(",
];

/// What `oyez` says on stderr: a message too, in the command line's code. Its stdout is what it
/// was asked for, and the lines it draws in a terminal.
pub const PRINTED: [&str; 1] = ["eprintln!("];

/// The lines of `source`, outside its tests and comments, where `sinks` take words not written
/// with `say!`: `format!` or a string, after the sink on its line.
pub fn unmarked(source: &str, sinks: &[&str]) -> Vec<usize> {
    let code = outside_tests(source);
    let unmarked = |line: &str| {
        let line = line.split(" // ").next().unwrap_or(line);
        // A sink in a pattern (`if let Err(why) = ...`, a match's `Err(why) =>`) takes no words.
        let arm = |at: usize| {
            let inside = line[at..].split_once('(').map(|(_, rest)| rest);
            inside.and_then(|rest| rest.split_once(')')).is_some_and(|(name, rest)| {
                name.chars().all(|c| c.is_alphanumeric() || c == '_') && rest.trim_start().starts_with("=>")
            })
        };
        let taking = |at: &usize| !line[..*at].ends_with("let ") && !arm(*at);
        let sunk = sinks.iter().flat_map(|sink| line.match_indices(sink).map(|(at, sink)| (at, sink.len())));
        sunk.filter(|(at, _)| taking(at)).map(|(at, sink)| (&line[at..], sink)).any(|(after, sink)| {
            let words = after.find("format!(").or_else(|| after.find('"'));
            let prefix = |at: usize| literal(&after[at..]).is_some_and(|words| only_a_prefix(&words));
            // A lone word read by a call of its own past the sink (`failed: text("failed")`) is a key.
            let key = |at: usize| {
                let called = after[..at].strip_suffix('(').and_then(|before| before.chars().last());
                at > sink
                    && called.is_some_and(|c| c.is_alphanumeric() || c == '_')
                    && literal(&after[at..])
                        .is_some_and(|words| words.chars().all(|c| c.is_ascii_lowercase() || c == '_'))
            };
            words.is_some_and(|at| {
                !after[..at].ends_with("say!(") && !after.contains("say!(") && !prefix(at) && !key(at)
            })
        })
    };
    let lines = code.lines().enumerate().filter(|(_, line)| !line.trim_start().starts_with("//"));
    lines.filter(|(_, line)| unmarked(line)).map(|(at, _)| at + 1).collect()
}

/// Each source file of the crates that say things, by its path from `root`, and its text.
pub fn sources(root: &Path) -> std::io::Result<Vec<(String, String)>> {
    let mut found = Vec::new();
    let mut folders: Vec<PathBuf> = SAID_IN.iter().map(|krate| root.join("crates").join(krate).join("src")).collect();
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder)? {
            let path = entry?.path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                let named = path.strip_prefix(root).unwrap_or(&path).to_string_lossy().into_owned();
                found.push((named, std::fs::read_to_string(&path)?));
            }
        }
    }
    found.sort();
    Ok(found)
}

/// The messages said in the workspace at `root` and not in its catalog, by file.
pub fn unlisted(root: &Path) -> std::io::Result<Vec<(String, Written)>> {
    let listed = listed(&std::fs::read_to_string(root.join(CATALOG))?);
    let said = sources(root)?.into_iter().flat_map(|(file, source)| {
        written(&source).into_iter().map(move |message| (file.clone(), message)).collect::<Vec<_>>()
    });
    Ok(said.filter(|(_, message)| !listed.contains(&message.words)).collect())
}

/// Whether `words` are only a command's name before words said elsewhere (`oyez mcp: {e}`).
fn only_a_prefix(words: &str) -> bool {
    let mut left = String::new();
    let mut depth = 0;
    for c in words.chars() {
        match c {
            '{' => depth += 1,
            '}' => depth -= 1,
            c if depth == 0 => left.push(c),
            _ => {}
        }
    }
    let named = left.strip_prefix("oyez").and_then(|rest| rest.strip_suffix(": "));
    left.trim().is_empty()
        || named.is_some_and(|name| {
            name.is_empty() || name.strip_prefix(' ').is_some_and(|name| name.chars().all(|c| c.is_ascii_lowercase()))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_handed_straight_to_an_error_are_a_message_not_marked() {
        let source = "let a = x.ok_or_else(|| format!(\"no {x}\"))?;\n\
                      let b = x.ok_or_else(|| say!(\"no {x}\"))?;\n\
                      return Err(\"a reason\".into());\n\
                      git::run(dir, &[\"worktree\", \"prune\"]).map_err(repo)?;\n\
                      // Err(\"in a comment\")\n\
                      self.trouble = Some(format!(\"not saved: {e}\").into());\n\
                      let c = Err(why); // \"quoted\" in a comment\n\
                      if let Err(printed) = git::run(&copy, &[\"worktree\", \"repair\"]) {\n\
                      Err(e) => Err(format!(\"{e}\")),\n\
                      failed: text(\"failed\")?,\n\
                      return Err(\"locked\");\n";
        assert_eq!(unmarked(source, &SINKS), [1, 3, 6, 9, 11], "a pattern takes no words; what comes after it may");
        let printed = "eprintln!(\"oyez: cannot {message}\");\nprintln!(\"{bar} starting {}\", name);\n";
        assert_eq!(unmarked(printed, &PRINTED), [1], "stdout is output and the terminal's own lines");
        let prefixed = "eprintln!(\"oyez status: {}\", say!(\"say working\"));\neprintln!(\"oyez mcp: {e}\");\n\
                        eprintln!(\"oyez: no {e}\");\n";
        assert_eq!(unmarked(prefixed, &PRINTED), [3], "a command's name before words said elsewhere is no words");
        let apart = "if failed.is_empty() { Ok(()) } else { Err(failed.join(\" \")) }\n\
                     Err(why) => Json::object([(\"content\", text(&why))]),\n\
                     Err(why) => Err(format!(\"no {why}\")),\n";
        assert_eq!(unmarked(apart, &SINKS), [3], "a space between words, and a pattern's arm, are no words");
        assert_eq!(unmarked(printed, &SINKS), Vec::<usize>::new(), "printing is the command line's alone");
    }

    #[test]
    fn a_message_is_said_with_say_its_escapes_read() {
        let source = "fn f() -> Result<(), String> {\n    Err(say!(\"the {name} folder \\u{b7} {}\", x))\n}\n";
        assert_eq!(written(source), [Written { words: "the {name} folder \u{b7} {}".into(), line: 2 }]);
        let core = "let a = crate::say!(\"in core\");\nlet b = oyez_core::say!(\n    \"on its own line\"\n);\n";
        let words: Vec<String> = written(core).into_iter().map(|w| w.words).collect();
        assert_eq!(words, ["in core", "on its own line"]);
    }

    #[test]
    fn a_long_message_goes_on_after_a_backslash_and_a_raw_one_as_written() {
        let source = "say!(\"one line, \\\n           then the next\");\nsay!(r#\"a \"quoted\" word\"#);\n";
        let words: Vec<String> = written(source).into_iter().map(|w| w.words).collect();
        assert_eq!(words, ["one line, then the next", "a \"quoted\" word"]);
    }

    #[test]
    fn what_the_tests_say_is_no_message() {
        let source = "say!(\"said\");\n\n#[cfg(test)]\nmod tests {\n    say!(\"a test's\");\n}\n";
        let words: Vec<String> = written(source).into_iter().map(|w| w.words).collect();
        assert_eq!(words, ["said"]);
        let helpers = "mod board;\n#[cfg(test)]\nmod test_support;\n\nfn main() {\n    say!(\"said\");\n}\n";
        let words: Vec<String> = written(helpers).into_iter().map(|w| w.words).collect();
        assert_eq!(words, ["said"], "a test module in a file of its own ends nothing here");
    }

    #[test]
    fn the_catalog_lists_each_message_as_its_code_writes_it() {
        let catalog = "# What oyez says\n\n## Task folders\n\n- `the {} folder is not a copy of {}`\n  \
                       status bar\n  > The skills folder is not a copy of acme/skills\n- `` `{}` names no repo ``\n  \
                       sheet\n\nA paragraph with `code` in it.\n";
        assert_eq!(listed(catalog), ["the {} folder is not a copy of {}", "`{}` names no repo"]);
    }

    #[test]
    fn no_message_names_a_mechanism_or_a_home_written_out() {
        assert_eq!(unsayable("The skills folder in this task is not a copy of acme/skills."), Vec::<&str>::new());
        assert_eq!(unsayable("~/oyez/work is not a folder"), Vec::<&str>::new());
        assert_eq!(unsayable("its worktree is there but left as it is"), ["worktree", "left as it is"]);
        assert_eq!(unsayable("git rev-parse: Failed to read"), ["rev-parse", "failed to"]);
        assert_eq!(unsayable("/Users/me/oyez is gone"), ["a home folder written out"]);
        assert_eq!(unsayable("Error: an unexpected, invalid answer"), ["error", "unexpected", "invalid"]);
        assert_eq!(unsayable("the terror of errors"), ["error"], "a word, not a part of one: errors is one");
    }
}

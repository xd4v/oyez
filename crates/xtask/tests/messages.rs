//! What oyez says, held to its catalog (decisions.md §16 "Messages"): every `say!` in the code is
//! in `docs/messages.md` and every message there is still said; none says what no message may;
//! words handed straight to an error go through `say!`, so a new message cannot skip the catalog.

use std::path::{Path, PathBuf};

use xtask::messages::{CATALOG, PRINTED, SINKS, listed, unlisted, unmarked, unsayable, written};

/// Files whose words are no message: each with why.
const NOT_MESSAGES: [(&str, &str); 3] = [
    ("crates/core/src/samples.rs", "the release's samples, read by whoever releases"),
    (
        "crates/core/src/limits.rs",
        "the open files limit, said by `cargo xtask check` alone: the app says nothing of it",
    ),
    ("crates/terminal/src/graphics.rs", "answers to a program's image protocol, read by the program"),
];

/// Files whose messages are not rewritten yet (`error-messages`): each batch takes its own out.
const NOT_YET: [&str; 3] = ["crates/app/src/updates.rs", "crates/core/src/install.rs", "crates/core/src/updates.rs"];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn sources() -> Vec<(String, String)> {
    xtask::messages::sources(&root()).unwrap()
}

fn catalog() -> String {
    std::fs::read_to_string(root().join(CATALOG)).unwrap()
}

#[test]
fn every_message_is_in_the_catalog_and_every_one_there_is_said() {
    let missing: Vec<String> = unlisted(&root())
        .unwrap()
        .into_iter()
        .map(|(file, message)| format!("{file}:{}: {}", message.line, message.words))
        .collect();
    assert!(missing.is_empty(), "said, and not in docs/messages.md (`cargo xtask messages`):\n{}", missing.join("\n"));
    let said: Vec<String> = sources().iter().flat_map(|(_, source)| written(source)).map(|m| m.words).collect();
    let stale: Vec<String> = listed(&catalog()).into_iter().filter(|words| !said.contains(words)).collect();
    assert!(stale.is_empty(), "in docs/messages.md, and said nowhere: {stale:#?}");
}

#[test]
fn no_message_says_what_no_message_may() {
    let catalog = catalog();
    let examples = catalog.lines().filter_map(|line| line.trim_start().strip_prefix("> ")).map(String::from);
    let said: Vec<String> = listed(&catalog).into_iter().chain(examples).collect();
    let wrong: Vec<String> = said
        .iter()
        .filter_map(|words| Some((words, unsayable(words))).filter(|(_, found)| !found.is_empty()))
        .map(|(words, found)| format!("{words}: {}", found.join(", ")))
        .collect();
    assert!(wrong.is_empty(), "decisions.md §16 \"Messages\":\n{}", wrong.join("\n"));
}

#[test]
fn words_handed_to_an_error_go_through_say() {
    let mut unmarked_at = Vec::new();
    for (file, source) in sources() {
        if NOT_MESSAGES.iter().any(|(not, _)| *not == file) || NOT_YET.contains(&file.as_str()) {
            continue;
        }
        let mut lines = unmarked(&source, &SINKS);
        if file.starts_with("crates/cli/") {
            lines.extend(unmarked(&source, &PRINTED));
        }
        let text: Vec<&str> = source.lines().collect();
        unmarked_at.extend(lines.into_iter().map(|line| format!("{file}:{line}: {}", text[line - 1].trim())));
    }
    assert!(unmarked_at.is_empty(), "a message not written with say!:\n{}", unmarked_at.join("\n"));
}

#[test]
fn the_files_not_yet_rewritten_are_still_there() {
    let root = root();
    let gone: Vec<&&str> = NOT_YET.iter().filter(|file| !root.join(file).exists()).collect();
    assert!(gone.is_empty(), "{gone:?}");
}

//! What oyez says, held to its catalog (decisions.md §16 "Messages"): every `say!` in the code is
//! in `docs/messages.md` and every message there is still said; none says what no message may;
//! words handed straight to an error go through `say!`, so a new message cannot skip the catalog.

use std::path::{Path, PathBuf};

use xtask::messages::{CATALOG, PRINTED, SINKS, listed, unlisted, unmarked, unsayable, written};

/// Files whose words are no message: each with why.
const NOT_MESSAGES: [(&str, &str); 2] = [
    ("crates/core/src/samples.rs", "the release's samples, read by whoever releases"),
    ("crates/terminal/src/graphics.rs", "answers to a program's image protocol, read by the program"),
];

/// Files whose messages are not rewritten yet (`error-messages`): each batch takes its own out.
const NOT_YET: [&str; 66] = [
    "crates/app/src/add_vault.rs",
    "crates/app/src/agents_model.rs",
    "crates/app/src/code_model.rs",
    "crates/app/src/diff_pane.rs",
    "crates/app/src/first_run.rs",
    "crates/app/src/new_task.rs",
    "crates/app/src/prefs.rs",
    "crates/app/src/reader.rs",
    "crates/app/src/settings_view.rs",
    "crates/app/src/shell.rs",
    "crates/app/src/socket_server.rs",
    "crates/app/src/space_view.rs",
    "crates/app/src/switcher.rs",
    "crates/app/src/task_file.rs",
    "crates/app/src/terminal_view.rs",
    "crates/app/src/trash.rs",
    "crates/app/src/updates.rs",
    "crates/app/src/vault_git.rs",
    "crates/app/src/vault_model.rs",
    "crates/app/src/vaults.rs",
    "crates/app/src/window.rs",
    "crates/app/src/workspace.rs",
    "crates/cli/src/args.rs",
    "crates/cli/src/main.rs",
    "crates/core/src/actions.rs",
    "crates/core/src/autocommit.rs",
    "crates/core/src/board.rs",
    "crates/core/src/callers.rs",
    "crates/core/src/changes.rs",
    "crates/core/src/checks.rs",
    "crates/core/src/connect/mod.rs",
    "crates/core/src/connect/server.rs",
    "crates/core/src/diff.rs",
    "crates/core/src/fs.rs",
    "crates/core/src/git.rs",
    "crates/core/src/hook_trust.rs",
    "crates/core/src/hooks.rs",
    "crates/core/src/install.rs",
    "crates/core/src/json.rs",
    "crates/core/src/kept.rs",
    "crates/core/src/limits.rs",
    "crates/core/src/looked.rs",
    "crates/core/src/ops.rs",
    "crates/core/src/process.rs",
    "crates/core/src/protocol.rs",
    "crates/core/src/repos_file.rs",
    "crates/core/src/runs.rs",
    "crates/core/src/settings.rs",
    "crates/core/src/setup.rs",
    "crates/core/src/socket.rs",
    "crates/core/src/space.rs",
    "crates/core/src/space_file.rs",
    "crates/core/src/sync.rs",
    "crates/core/src/task/frontmatter.rs",
    "crates/core/src/task/mod.rs",
    "crates/core/src/task_folder.rs",
    "crates/core/src/updates.rs",
    "crates/core/src/vault.rs",
    "crates/core/src/watch.rs",
    "crates/core/src/windows.rs",
    "crates/core/src/yaml.rs",
    "crates/core/src/you.rs",
    "crates/mcp/src/lib.rs",
    "crates/mcp/src/live.rs",
    "crates/mcp/src/tools.rs",
    "crates/terminal/src/pty.rs",
];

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

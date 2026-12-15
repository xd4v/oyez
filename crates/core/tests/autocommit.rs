//! The vault's auto-commit against a real repository: a burst is one commit saying each change,
//! an agent's files are its own commit, and a file being rewritten is only ever committed whole.

mod common;

use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::process::Command;

use common::TempDir;
use oyez_core::autocommit::{commit_all, pending};

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "commit.gpgsign=false", "-c", "init.defaultBranch=main"])
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).unwrap()
}

/// A vault: a repository with one board and one task committed, git's identity set for it.
fn vault() -> TempDir {
    let dir = TempDir::new();
    git(&dir.0, &["init", "-q"]);
    git(&dir.0, &["config", "user.name", "David"]);
    git(&dir.0, &["config", "user.email", "david@example.com"]);
    git(&dir.0, &["config", "commit.gpgsign", "false"]);
    fs::create_dir_all(dir.0.join("boards/b")).unwrap();
    fs::write(dir.0.join("boards/b/board.yml"), "columns: [todo, doing, done]\n").unwrap();
    fs::write(dir.0.join("boards/b/old.md"), "---\nstatus: todo\n---\n# Old\n").unwrap();
    fs::create_dir_all(dir.0.join("work/b/old")).unwrap();
    fs::write(dir.0.join("work/b/old/scratch"), "not the board's").unwrap();
    git(&dir.0, &["add", "boards"]);
    git(&dir.0, &["commit", "-q", "-m", "first"]);
    dir
}

#[test]
fn a_burst_of_changes_is_one_commit_saying_each() {
    let vault = vault();
    fs::write(vault.0.join("boards/b/old.md"), "---\nstatus: doing\n---\n# Old\n").unwrap();
    for n in 0..20 {
        fs::write(vault.0.join(format!("boards/b/new-{n}.md")), "---\nstatus: todo\n---\n# New\n").unwrap();
    }
    let changes = pending(&vault.0).unwrap();
    assert_eq!(changes.len(), 21, "the board's files only, not work/");
    commit_all(&vault.0, &changes, &HashMap::new()).unwrap();
    assert_eq!(git(&vault.0, &["rev-list", "--count", "HEAD"]).trim(), "2", "one commit");
    let message = git(&vault.0, &["log", "-1", "--format=%B"]);
    assert!(message.starts_with("21 tasks: "), "{message}");
    assert!(
        message.contains("\nold: todo \u{2192} doing\n") && message.contains("\nnew-7: created in todo\n"),
        "{message}"
    );
    assert!(message.contains("\nTask-Id: old\n") && message.contains("\nTask-Id: new-19\n"), "{message}");
    assert!(pending(&vault.0).unwrap().is_empty(), "nothing left");
    assert!(!git(&vault.0, &["ls-files"]).contains("work/"), "a task folder is never committed");
}

#[test]
fn the_files_shared_beside_the_boards_are_committed_with_them() {
    let vault = vault();
    fs::write(vault.0.join("template.md"), "# {title}\n\n## Spec\n{spec}\n").unwrap();
    fs::write(vault.0.join("repos.yml"), "github.com/me/a:\n").unwrap();
    fs::write(vault.0.join("README.md"), "mine, not the vault's to commit").unwrap();
    let changes = pending(&vault.0).unwrap();
    let paths: Vec<&str> = changes.iter().map(|(changed, _)| changed.path.as_str()).collect();
    assert_eq!(paths, ["repos.yml", "template.md"]);
}

#[test]
fn an_agent_s_files_are_its_own_commit_authored_by_it() {
    let vault = vault();
    fs::write(vault.0.join("boards/b/old.md"), "---\nstatus: doing\n---\n# Old\n").unwrap();
    fs::write(vault.0.join("boards/b/mine.md"), "---\nstatus: todo\n---\n# Mine\n").unwrap();
    let agents = HashMap::from([("boards/b/old.md".to_string(), "Claude Code".to_string())]);
    commit_all(&vault.0, &pending(&vault.0).unwrap(), &agents).unwrap();
    let log = git(&vault.0, &["log", "-2", "--format=%an <%ae> | %cn | %s"]);
    assert_eq!(
        log.lines().collect::<Vec<_>>(),
        [
            "David <david@example.com> | David | mine: created in todo",
            "Claude Code <david@example.com> | David | old: todo \u{2192} doing"
        ]
    );
    fs::remove_file(vault.0.join("boards/b/mine.md")).unwrap();
    commit_all(&vault.0, &pending(&vault.0).unwrap(), &HashMap::new()).unwrap();
    assert_eq!(git(&vault.0, &["log", "-1", "--format=%s"]).trim(), "mine: deleted");
}

#[test]
fn a_file_being_rewritten_is_only_ever_committed_whole() {
    let vault = vault();
    let path = vault.0.join("boards/b/old.md");
    let writer = {
        let path = path.clone();
        std::thread::spawn(move || {
            for n in 0..400 {
                let text = format!("---\nstatus: todo\nround: {n}\n---\n# Old\n{}\nend\n", "line\n".repeat(200));
                oyez_core::fs::write_atomic(&path, text.as_bytes()).unwrap();
            }
        })
    };
    while !writer.is_finished() {
        let changes = pending(&vault.0).unwrap();
        if !changes.is_empty() {
            commit_all(&vault.0, &changes, &HashMap::new()).unwrap();
        }
    }
    writer.join().unwrap();
    let shas = git(&vault.0, &["rev-list", "HEAD"]);
    assert!(shas.lines().count() > 2, "it committed while the file was written");
    for sha in shas.lines() {
        let text = git(&vault.0, &["show", &format!("{sha}:boards/b/old.md")]);
        assert!(text.ends_with("end\n") || text.ends_with("# Old\n"), "a half-written file in {sha}");
    }
    let files = git(&vault.0, &["log", "--name-only", "--format="]);
    assert!(!files.contains("oyez-tmp"), "never a temp file: {files}");
}

#[test]
fn a_vault_with_no_git_has_nothing_to_commit_and_is_left_as_it_was() {
    // Made by hand without one, its owner's choice: oyez works without git. Made a repository, its
    // done tasks would all have got there now (the timeline reads when from its history).
    let dir = TempDir::new();
    fs::create_dir_all(dir.0.join("boards/b")).unwrap();
    fs::write(dir.0.join("boards/b/old.md"), "---\nstatus: todo\n---\n# Old\n").unwrap();
    assert_eq!(pending(&dir.0).unwrap(), Vec::new());
    assert!(!dir.0.join(".git").exists(), "no repository made");
}

#[test]
fn a_lock_a_git_left_long_ago_is_taken_away_and_a_fresh_one_waited_for() {
    let vault = vault();
    fs::write(vault.0.join("boards/b/old.md"), "---\nstatus: doing\n---\n# Old\n").unwrap();
    let lock = vault.0.join(".git/index.lock");
    fs::write(&lock, "").unwrap();
    let changes = pending(&vault.0).unwrap();
    // Another git at work in the vault: tried again with the next change, nothing said.
    let busy = commit_all(&vault.0, &changes, &HashMap::new()).unwrap_err();
    assert_eq!(oyez_core::autocommit::not_committed(&busy), None, "{busy}");
    assert!(lock.exists(), "a fresh lock is another git's");
    // Left by a git that ended long ago (a crash): taken away, as git says to.
    let long_ago = std::time::SystemTime::now() - oyez_core::autocommit::LOCK_LEFT - std::time::Duration::from_secs(1);
    fs::File::options().write(true).open(&lock).unwrap().set_modified(long_ago).unwrap();
    commit_all(&vault.0, &changes, &HashMap::new()).unwrap();
    assert!(!lock.exists());
    assert_eq!(git(&vault.0, &["rev-list", "--count", "HEAD"]).trim(), "2", "committed");
}

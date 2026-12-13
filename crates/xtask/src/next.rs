//! `cargo xtask release --new`: the next release's card (`docs/RELEASING.md`). Its version from
//! the last tag and the commits since, what it holds from git, its spec for its agent. Decided
//! here from what git and the vault say; `main.rs` asks them.

use oyez_core::task::TaskId;
use oyez_core::updates::Version;
use oyez_core::vault::Vault;

/// The board release cards are on.
pub const BOARD: &str = "releases";

/// How far a release moves the version.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bump {
    /// Something a user would feel.
    Minor,
    /// Fixes only.
    Patch,
}

impl Bump {
    pub fn parse(word: &str) -> Option<Bump> {
        match word {
            "minor" => Some(Bump::Minor),
            "patch" => Some(Bump::Patch),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Bump::Minor => "minor",
            Bump::Patch => "patch",
        }
    }
}

/// The newest release among `git tag --list 'v*'`'s lines; none before the first.
pub fn last_release(tags: &str) -> Option<Version> {
    tags.lines().filter_map(|tag| Version::parse(tag.trim().strip_prefix('v')?)).max()
}

/// What the commits since the last release ask for, from their subjects (`git log --format=%s`):
/// a minor when one is a `feat`, else a patch.
pub fn suggested(subjects: &str) -> Bump {
    // `feat: `, `feat(app): `, `feat!: `: the type is what comes before a scope, a `!` or the colon.
    let feat =
        |subject: &str| subject.split_once(':').is_some_and(|(kind, _)| kind.split(['(', '!']).next() == Some("feat"));
    if subjects.lines().any(feat) { Bump::Minor } else { Bump::Patch }
}

/// `version` moved on by `bump`.
pub fn bumped(version: Version, bump: Bump) -> Version {
    match bump {
        Bump::Minor => Version { minor: version.minor + 1, patch: 0, ..version },
        Bump::Patch => Version { patch: version.patch + 1, ..version },
    }
}

/// A release's card id: `v0-2-0` (an id is a slug).
pub fn card_id(version: Version) -> String {
    format!("v{}-{}-{}", version.major, version.minor, version.patch)
}

/// A task the release holds: its id, its board, its title as the board shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Held {
    pub id: String,
    pub board: String,
    pub title: String,
}

/// The tasks a release holds: those whose branch is in `main` and was not in the last release
/// (`branches`, `git branch --list 'task/*' --merged main --no-merged <tag>`), done on their
/// board. Done keeps out a task just started, whose new branch is only main as it was.
pub fn held(branches: &str, vault: &Vault) -> Vec<Held> {
    let mut held: Vec<Held> = branches
        .lines()
        .filter_map(|branch| TaskId::parse(branch.trim().strip_prefix("task/")?).ok())
        .filter_map(|id| {
            let board = vault.boards().find(|board| board.task(&id).is_some())?;
            let task = board.task(&id)?;
            (task.status.is_some() && task.status.as_deref() == board.config().done()).then(|| Held {
                id: id.to_string(),
                board: board.name().to_string(),
                title: task.title.clone().unwrap_or_else(|| id.to_string()),
            })
        })
        .collect();
    held.sort_by(|a, b| a.id.cmp(&b.id));
    held
}

/// The card's spec: what the release is, what it holds, and what its agent does.
pub fn spec(version: Version, bump: Bump, since: Version, held: &[Held]) -> String {
    let tasks = match held {
        [] => format!("No task landed since it: the commits are what it holds (`git log v{since}..main`).\n"),
        held => held.iter().map(|task| format!("- `{}` ({}): {}\n", task.id, task.board, task.title)).collect(),
    };
    format!(
        "**Release oyez {version}**, a {bump}, since v{since}. How a release goes is `docs/RELEASING.md`.\n\n\
         What it holds, each task whose branch is in main and was not in v{since}:\n\n{tasks}\n\
         Its agent, in this task's copy of the repo:\n\n\
         1. Sets `version = \"{version}\"` in the workspace's `Cargo.toml`.\n\
         2. Writes `CHANGELOG.md`'s entry, at its top: `## {version} \u{b7} <the day it goes out>`, then its \
         headline, what a user would feel, at most 140 characters, then a line for each change a user would \
         feel. From the tasks above, their titles and `## Implementation` (`oyez task show <id>`), not the \
         commits; nothing for refactors, tests or docs.\n\
         3. Titles this task with the headline.\n\
         4. Runs `cargo xtask release --samples` and commits its folder with the rest.\n\
         5. Moves this task to review, where every test, the signed build and the upgrade checks run.\n",
        bump = bump.name(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn version(text: &str) -> Version {
        Version::parse(text).unwrap()
    }

    #[test]
    fn the_last_release_is_the_newest_tag_by_its_version() {
        assert_eq!(last_release("v0.1.0\nv0.10.0\nv0.9.2\n"), Some(version("0.10.0")), "by number, not by text");
        assert_eq!(last_release("v0.1.0\nnightly\nv0.2\n"), Some(version("0.1.0")), "what is not a release is not");
        assert_eq!(last_release(""), None);
    }

    #[test]
    fn a_feat_since_the_last_release_makes_a_minor_else_a_patch() {
        assert_eq!(suggested("fix: a hook\nfeat: drag a board\ndocs: the plan\n"), Bump::Minor);
        assert_eq!(suggested("feat(app): drag\n"), Bump::Minor, "with a scope");
        assert_eq!(suggested("feat!: a vault format\n"), Bump::Minor, "breaking, in 0.x still a minor");
        assert_eq!(suggested("fix: a hook\nchore: serde\nMerge branch 'main' into task/x\n"), Bump::Patch);
        assert_eq!(suggested("fix: the feature flag\nrefactor: features\n"), Bump::Patch, "a word, not a type");
        assert_eq!(suggested(""), Bump::Patch);
    }

    #[test]
    fn a_minor_resets_the_patch_and_a_patch_counts_on() {
        assert_eq!(bumped(version("0.1.3"), Bump::Minor), version("0.2.0"));
        assert_eq!(bumped(version("0.1.3"), Bump::Patch), version("0.1.4"));
        assert_eq!(bumped(version("1.4.0"), Bump::Minor), version("1.5.0"));
    }

    #[test]
    fn a_card_is_named_after_its_version() {
        assert_eq!(card_id(version("0.2.0")), "v0-2-0");
        assert!(oyez_core::task::TaskId::parse(&card_id(version("10.11.12"))).is_ok());
    }

    #[test]
    fn a_release_holds_the_tasks_done_whose_branch_is_new_in_main() {
        let vault = Vault::from_raw([
            ("boards/oyez/board.yml", "columns: [todo, ongoing, review, done]\n"),
            ("boards/oyez/drag-boards.md", "---\nstatus: done\n---\n# Drag a board in the sidebar\n"),
            ("boards/oyez/fix-hook.md", "---\nstatus: done\n---\n# A hook never hangs\n"),
            ("boards/oyez/just-started.md", "---\nstatus: ongoing\n---\n# Just started\n"),
            ("boards/site/board.yml", "columns: [todo, shipped]\n"),
            ("boards/site/hero.md", "---\nstatus: shipped\n---\n# The hero\n"),
        ]);
        let branches = "task/fix-hook\ntask/just-started\ntask/drag-boards\ntask/hero\ntask/gone\nmain\n";
        let task =
            |id: &str, board: &str, title: &str| Held { id: id.into(), board: board.into(), title: title.into() };
        assert_eq!(
            held(branches, &vault),
            [
                task("drag-boards", "oyez", "Drag a board in the sidebar"),
                task("fix-hook", "oyez", "A hook never hangs"),
                task("hero", "site", "The hero"),
            ],
            "done in its board's last column, by id; a branch with no task, or a task not done, left out"
        );
    }

    #[test]
    fn the_spec_lists_what_it_holds_and_says_what_its_agent_does() {
        let held = [
            Held { id: "drag-boards".into(), board: "oyez".into(), title: "Drag a board in the sidebar".into() },
            Held { id: "hero".into(), board: "landing-page".into(), title: "The hero".into() },
        ];
        let spec = spec(version("0.2.0"), Bump::Minor, version("0.1.0"), &held);
        assert!(spec.starts_with("**Release oyez 0.2.0**, a minor, since v0.1.0."), "{spec}");
        assert!(
            spec.contains("\n- `drag-boards` (oyez): Drag a board in the sidebar\n- `hero` (landing-page): The hero\n")
        );
        for step in ["`version = \"0.2.0\"`", "`## 0.2.0 \u{b7} ", "140 characters", "--samples", "review"] {
            assert!(spec.contains(step), "{step}: {spec}");
        }
        assert!(spec.contains("docs/RELEASING.md"), "{spec}");
        let empty = super::spec(version("0.1.1"), Bump::Patch, version("0.1.0"), &[]);
        assert!(empty.contains("a patch") && empty.contains("No task"), "{empty}");
        assert!(empty.contains("`git log v0.1.0..main`"), "{empty}");
    }
}

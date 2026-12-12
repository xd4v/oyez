//! The first task a new vault can start with (`docs/plans/agent-onboarding.md`): setting oyez up.
//! Its spec is a brief for the agent the person chose in the welcome, who starts it on this file:
//! to fit the vault to their repos and the way they work. Shipped with the app, versioned with it,
//! and tested against the formats it teaches, so it never drifts from them.

/// Its id, and its file's name in the first board.
pub const ID: &str = "set-up-oyez";

/// The `oyez` command its shell runs at its first prompt: the banner, the agents to connect, one
/// to start on this task.
pub const WELCOME: &str = "welcome";

/// The brief, as shipped: a task file whose `{created}` is the day it is made.
pub const BRIEF: &str = include_str!("first_task/brief.md");

/// The task file, made `created` (`2026-12-12`).
pub fn file(created: &str) -> String {
    BRIEF.replace("{created}", created)
}

/// Makes a vault at `root` that starts with this task in `board` (the first run's Set up with an
/// agent): the vault as `ops::create_vault` makes one, the task, and its space, its shell alone
/// greeting you (`WELCOME`), where the window opens. A vault there already gets the task if it has
/// none, and keeps it as it is if it has. Disk and git: off the UI thread.
pub fn create(root: &std::path::Path, board: &str, created: &str) -> Result<(), crate::ops::OpError> {
    use crate::ops::OpError;
    use crate::space_file;
    use crate::task::TaskId;
    crate::ops::create_vault(root, board)?;
    let vault = crate::vault::Vault::load(root).map_err(|e| OpError::Invalid(e.to_string()))?;
    let id = TaskId::parse(ID).map_err(|e| OpError::Invalid(e.to_string()))?;
    if !vault.is_taken(ID) {
        let path = crate::ops::task_path(root, board, &id);
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder).map_err(OpError::Io)?;
        }
        match crate::fs::write_new(&path, file(created).as_bytes()) {
            Err(e) if e.kind() != std::io::ErrorKind::AlreadyExists => return Err(OpError::Io(e)),
            _ => {}
        }
    }
    let state = |e: crate::state::StateFileError| OpError::Invalid(e.to_string());
    if space_file::load(root, &id).map_err(state)?.is_none() {
        // Its shell alone, the task file closed (David, 12 December 2026: the welcome first;
        // ⇧⌘E shows the brief); the shell greets you: the banner, the agents, one to start.
        let space = space_file::SavedSpace {
            layout: crate::space::Layout::default(),
            panes: std::collections::BTreeMap::from([(
                crate::space::PaneId(0),
                space_file::SavedPane { first: Some(WELCOME.to_string()), ..space_file::SavedPane::default() },
            )]),
            arrange: None,
        };
        space_file::save(root, &id, &space).map_err(state)?;
    }
    crate::windows::save(root, &[crate::windows::Location::Space(id)]).map_err(state)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::task::{Task, Value};

    /// Each example of a vault file the brief shows: the file named first, in backticks, in the
    /// paragraph before its fence (`repos.yml`), and the example's text.
    fn examples(brief: &str) -> Vec<(String, String)> {
        let named = |line: &str| {
            let words = line.split('`').skip(1).step_by(2);
            words.into_iter().find(|word| word.ends_with(".yml") || word.ends_with(".md")).map(String::from)
        };
        let (mut examples, mut paragraph, mut said) = (Vec::new(), false, None);
        let mut lines = brief.lines();
        while let Some(line) = lines.next() {
            if line.trim_start().starts_with("```") {
                let body = lines.by_ref().take_while(|line| !line.trim_start().starts_with("```"));
                let body: String = body.map(|line| format!("{line}\n")).collect();
                examples.extend(said.take().map(|file| (file, body)));
                paragraph = false;
            } else if line.trim().is_empty() {
                paragraph = false;
            } else {
                if !paragraph {
                    said = None;
                }
                said = said.or_else(|| named(line));
                paragraph = true;
            }
        }
        examples
    }

    #[test]
    fn the_first_task_is_a_task_made_today() {
        let task = Task::from_raw(&file("2026-12-12"));
        assert_eq!(task.title(), Some("Set up oyez"));
        assert_eq!(task.status(), Some("todo"));
        assert_eq!(task.field("created"), Some(&Value::Text("2026-12-12".into())));
        let sections: Vec<_> = task.sections().map(|(name, _)| name).collect();
        assert_eq!(sections, ["Spec", "Implementation", "Open questions"]);
    }

    #[test]
    fn it_speaks_to_the_agent_the_person_chose_never_about_it() {
        // The person chose the agent in the welcome, which starts it on this file (David, 12
        // December 2026): what the brief says is for that agent alone.
        let spec = Task::from_raw(&file("2026-12-12")).section_named("Spec").unwrap_or_default().to_string();
        for aside in ["your agent", "To start", "by hand", "Settings \u{203a} Agents (\u{2318},)"] {
            assert!(!spec.contains(aside), "{aside:?} is said to the person, not the agent");
        }
    }

    #[test]
    fn its_implementation_asks_what_every_new_task_asks() {
        let asks = |raw: &str| Task::from_raw(raw).section_named("Implementation").map(|text| text.trim().to_string());
        let default = crate::template::DEFAULT.replace("{title}", "t").replace("{spec}", "s");
        assert_eq!(asks(&file("2026-12-12")), asks(&default), "the template's note, word for word");
    }

    #[test]
    fn each_file_it_shows_reads_as_oyez_reads_that_file() {
        let examples = examples(BRIEF);
        let named: Vec<_> = examples.iter().map(|(file, _)| file.as_str()).collect();
        assert_eq!(named, ["board.yml", "repos.yml"], "an example of each, said by the line before it");
        for (file, raw) in examples {
            match file.as_str() {
                "board.yml" => {
                    let board = crate::board::BoardConfig::from_raw(&raw).expect("board.yml reads");
                    assert!(board.bad_hooks.is_empty() && board.unknown_hooks.is_empty(), "{board:?}");
                    assert!(!board.on_status.is_empty(), "its hooks read, not skipped as unknown keys");
                    let hooked = board.on_status.iter().map(|(column, _)| column);
                    assert!(hooked.into_iter().all(|column| board.columns.contains(column)), "hooks on columns");
                }
                _ => {
                    let repos = crate::repos_file::Repos::from_raw(&raw).expect("repos.yml reads");
                    assert!(repos.bad.is_empty() && !repos.repos.is_empty(), "{repos:?}");
                    assert!(repos.repos.iter().all(|(_, setup)| !setup.is_empty()), "with its setup");
                }
            }
        }
    }

    #[test]
    fn the_variables_it_names_are_those_a_pane_and_a_setup_command_have() {
        let plan = crate::task_folder::Plan {
            dir: "/w".into(),
            branch: "task/x".into(),
            worktrees: Vec::new(),
            missing: Vec::new(),
            invalid: Vec::new(),
            open_in: "/w".into(),
        };
        let task = crate::task::TaskId::parse(ID).unwrap();
        let pane = crate::task_folder::env(std::path::Path::new("/v"), "tasks", &task, &plan);
        let mut named = Vec::new();
        for (at, _) in BRIEF.match_indices('$') {
            let name: String = BRIEF[at + 1..].chars().take_while(|c| c.is_ascii_uppercase() || *c == '_').collect();
            named.push(name);
        }
        assert!(named.iter().any(|name| name == "OYEZ_VAULT"), "it says where the vault is");
        for name in named {
            let known = pane.contains_key(&name) || crate::setup::VARIABLES.contains(&name.as_str());
            assert!(known, "${name} is given to no pane and no setup command");
        }
    }
}

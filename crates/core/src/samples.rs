//! One of each file oyez writes, as this version writes it (`docs/RELEASING.md`, Upgrades): a
//! release keeps them in `crates/core/tests/from/<version>/` (`cargo xtask release --samples`),
//! never edited after, and every later version must read each release's as it was written. The
//! values are not the defaults, so a misread shows.
//!
//! A folder holds `app/` (oyez's folder of this Mac), `vault/` (its boards and its `.oyez/`) and
//! `home/` (the agents' configs, as connecting writes them).

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::agents::Harness;
use crate::board::{BoardConfig, Hook};
use crate::checks::{self, Check, Checks, State};
use crate::connect::{self, Hooked, Profile};
use crate::hook_trust::{self, Trust, Trusted};
use crate::kept::{self, Range};
use crate::looked::{self, Mark, Marks};
use crate::ops::{self, NewTask};
use crate::repos_file::{self, Repos};
use crate::settings::{self, Agents, Boards, General, KnownVault, Settings};
use crate::space::{PaneId, Preset};
use crate::space_file::{self, AgentSession, SavedPane, SavedSpace};
use crate::task::{Task, TaskId, Value};
use crate::task_folder::{self, Clones};
use crate::updates::Version;
use crate::vault::Vault;
use crate::windows::{self, Location};
use crate::{goto, state, you};

/// Everything the samples say, as today's code reads it.
#[derive(Clone, Debug, PartialEq)]
pub struct Samples {
    pub settings: Settings,
    pub clones: Clones,
    pub trust: Trust,
    pub windows: Vec<Location>,
    pub recent: Vec<TaskId>,
    pub greeted: Option<String>,
    pub space: Option<SavedSpace>,
    pub kept: Vec<Range>,
    pub marks: Marks,
    pub checks: Checks,
    pub board: BoardConfig,
    pub repos: Repos,
    pub task: Seen,
    /// Each agent's config, by its harness's name, and whether today's oyez takes it for its own.
    pub agents: Vec<(String, Hooked)>,
}

/// A task file as the board and its space read it: its fields and its spec. Not its other
/// sections: they come from the template, which each version may word anew.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Seen {
    pub title: Option<String>,
    pub status: Option<String>,
    pub assignee: Option<String>,
    pub created: Option<String>,
    pub repos: Vec<String>,
    pub spec: Option<String>,
}

const HOME: &str = "/Users/sample";
const OYEZ: &str = "/Applications/oyez.app/Contents/MacOS/oyez";
const BOARD: &str = "oyez";
const TASK: &str = "drag-cards";
const REPO: &str = "github.com/sample/app";
const HOST: &str = "git@github.com";

/// `board.yml` as a person writes it, every part this version reads.
const BOARD_YML: &str = "\
# The board's columns, its hooks and its layouts.
columns: [todo, ongoing, review, done]
hooks:
  on_status:
    review:
    - name: quality check
      cmd: oyez send \"Run the quality check.\"
    done:
    - cargo test
    - name: push
      cmd: |
        git push
        echo pushed
layouts:
  review: review
  ongoing: agent-task
";

/// `repos.yml` as a person writes it.
const REPOS_YML: &str = "\
github.com/sample/app:
  setup:
    - ln -sf \"$MAIN_CHECKOUT/.env\" .env
    - npm install
";

fn path(at: &str) -> PathBuf {
    Path::new(HOME).join(at)
}

/// The hooks you trusted: a board's, and a repo's setup.
fn trusted() -> [Trusted; 2] {
    [
        Trusted { board: BOARD.into(), column: "done".into(), cmd: "cargo test".into() },
        Trusted::setup(REPO, "npm install"),
    ]
}

fn task() -> TaskId {
    TaskId::parse(TASK).expect("a task id")
}

/// What the samples say, as this version writes them.
pub fn expected() -> Samples {
    let hook = |name: Option<&str>, cmd: &str| Hook { name: name.map(String::from), cmd: cmd.into() };
    let mut trust = Trust::default();
    for hook in trusted() {
        trust.add(&hook.board, &hook.column, &hook.cmd);
    }
    Samples {
        settings: Settings {
            vaults: vec![
                KnownVault { name: "work".into(), path: path("vault") },
                KnownVault { name: "perso".into(), path: path("perso") },
            ],
            current: Some(path("perso")),
            boards: Boards {
                confirm_hooks: false,
                open_layout: false,
                since_you_looked: false,
                fold_tests: false,
                fold_generated: false,
            },
            agents: Agents { open_panes: false, back_at_launch: true },
            general: General { check_updates: false },
            keys: vec![("SplitRight".into(), "cmd-shift-d".into())],
            username: Some("sample".into()),
        },
        clones: Clones::from([(REPO.to_string(), path("app"))]),
        trust,
        windows: vec![Location::Space(task()), Location::Board(BOARD.into()), Location::Done(BOARD.into())],
        recent: vec![task()],
        greeted: Some("sample".into()),
        space: Some(space()),
        kept: vec![Range {
            repo: "app".into(),
            git: path("app/.git"),
            fork: "0123456789abcdef0123456789abcdef01234567".into(),
            tip: "89abcdef0123456789abcdef0123456789abcdef".into(),
            added: 184,
            removed: 22,
        }],
        marks: Marks::from([(
            "src/board.rs".to_string(),
            Mark { at: "fedcba9876543210fedcba9876543210fedcba98".into(), blob: "0f1e2d3c".into() },
        )]),
        checks: Checks {
            column: "done".into(),
            at: SystemTime::UNIX_EPOCH + Duration::from_secs(1_765_620_000),
            checks: vec![
                Check { title: "cargo test".into(), state: State::Failed, said: Some("40 passed, 1 failed".into()) },
                Check { title: "push".into(), state: State::NotRun, said: None },
            ],
            since: None,
            back_in: Some("review".into()),
        },
        board: BoardConfig {
            columns: ["todo", "ongoing", "review", "done"].map(String::from).to_vec(),
            on_status: vec![
                ("review".into(), vec![hook(Some("quality check"), "oyez send \"Run the quality check.\"")]),
                ("done".into(), vec![hook(None, "cargo test"), hook(Some("push"), "git push\necho pushed\n")]),
            ],
            layouts: Some(vec![("review".into(), Some(Preset::Review)), ("ongoing".into(), Some(Preset::AgentTask))]),
            ..BoardConfig::default()
        },
        repos: Repos {
            repos: vec![(
                REPO.into(),
                vec![hook(None, "ln -sf \"$MAIN_CHECKOUT/.env\" .env"), hook(None, "npm install")],
            )],
            bad: Vec::new(),
        },
        task: Seen {
            title: Some("Drag cards between columns".into()),
            status: Some("review".into()),
            assignee: Some("sample".into()),
            created: Some("2026-12-13".into()),
            repos: vec![REPO.into()],
            spec: Some("A card dragged to another column moves its task there.".into()),
        },
        agents: Harness::ALL.iter().map(|harness| (harness.name().to_string(), Hooked::Yes)).collect(),
    }
}

/// What the samples `version` wrote should read as today: `expected()`, less what was added
/// after it. A value a later version adds to the samples goes here as the default it reads as
/// in older ones, with the version that added it, so this is the history of what oyez writes.
pub fn expected_from(version: &str) -> Samples {
    let mut samples = expected();
    let before = |added: &str| Version::parse(version) < Version::parse(added);
    // Settings › Agents' agents back at launch (agents-outlive-quit), after 0.1.0: off unsaid.
    if before("0.1.1") {
        samples.settings.agents.back_at_launch = false;
    }
    // `create_and_start_task` asks you first, after 0.1.1: Codex's table from before has no prompt
    // for it, so it reads out of date, and is connected again at launch.
    if before("0.1.2") {
        for (harness, hooked) in &mut samples.agents {
            if harness == Harness::Codex.name() {
                *hooked = Hooked::Stale;
            }
        }
    }
    samples
}

/// The space of the sample task: an agent that can be resumed, the task file beside it, laid
/// out as review the next time it opens.
fn space() -> SavedSpace {
    let mut space = space_file::fresh();
    let agent = SavedPane {
        cwd: Some(path("work/oyez/drag-cards/app")),
        agent: Some(AgentSession { harness: Some("claude".into()), resume: "claude --resume 5f1c".into(), seen: true }),
        ..SavedPane::default()
    };
    space.panes.insert(PaneId(0), agent);
    space.arrange = Some(Preset::Review);
    space
}

/// Writes the samples into `dir` with this version's own code.
pub fn write(dir: &Path) -> Result<(), String> {
    let samples = expected();
    let (app, vault, home) = (dir.join("app"), dir.join("vault"), dir.join("home"));
    settings::save(&app.join("settings.json"), &samples.settings).map_err(said("settings.json"))?;
    task_folder::save_clones(&app.join("repos.json"), &samples.clones).map_err(said("repos.json"))?;

    // The vault's files as a person writes them, then a task as oyez makes and starts one. No
    // `git init`: the samples live in oyez's own repo.
    let board = vault.join("boards").join(BOARD);
    std::fs::create_dir_all(&board).map_err(said("boards"))?;
    std::fs::write(board.join("board.yml"), BOARD_YML).map_err(said("board.yml"))?;
    std::fs::write(vault.join(repos_file::FILE), REPOS_YML).map_err(said("repos.yml"))?;
    let loaded = Vault::load(&vault).map_err(said("the vault"))?;
    let seen = &samples.task;
    let new = NewTask {
        board: BOARD,
        title: seen.title.as_deref().unwrap_or_default(),
        status: seen.status.as_deref(),
        id: Some(TASK),
        spec: seen.spec.as_deref().unwrap_or_default(),
        created: seen.created.as_deref().unwrap_or_default(),
        repos: &[REPO],
        template: crate::template::DEFAULT,
    };
    let (_, file) = ops::create_task(&vault, &loaded, &new).map_err(said("the task"))?;
    let assignee = Value::Text(seen.assignee.clone().unwrap_or_default());
    Task::edit_file(&file, |task| task.set_field("assignee", assignee)).map_err(said("the task"))?;

    // Its `.oyez/`, each file by the code that keeps it.
    for hook in trusted() {
        hook_trust::trust(&vault, &hook).map_err(said("hooks-trusted.json"))?;
    }
    windows::save(&vault, &samples.windows).map_err(said("windows.json"))?;
    let recent = state::prepare(&vault, Path::new("recent.json")).map_err(said("recent.json"))?;
    crate::fs::write_atomic(&recent, goto::recent_text(&samples.recent).as_bytes()).map_err(said("recent.json"))?;
    you::keep(&vault, HOST, samples.greeted.as_deref().unwrap_or_default()).map_err(said("greeted.json"))?;
    let space = samples.space.as_ref().ok_or("no space in the samples")?;
    space_file::save(&vault, &task(), space).map_err(said("the space"))?;
    kept::save(&vault, &task(), &samples.kept).map_err(said("kept"))?;
    for (shown, mark) in &samples.marks {
        looked::set(&vault, &task(), shown, Some(mark.clone())).map_err(said("looked"))?;
    }
    checks::save(&vault, &task(), &samples.checks).map_err(said("checks"))?;
    // In a vault it keeps `.oyez/` out of git; here it would keep the samples out of the commit.
    let ignore = vault.join(state::STATE_DIR).join(".gitignore");
    std::fs::remove_file(&ignore).map_err(said(".oyez/.gitignore"))?;

    // Each agent connected as Settings › Agents connects it; Claude Code's server goes through
    // its own `claude mcp`, so only its hooks are written, as connecting writes them.
    let backups = dir.join("backups");
    for harness in Harness::ALL {
        let profile = Profile { harness, folder: harness.default_folder(&home) };
        std::fs::create_dir_all(&profile.folder).map_err(said("home"))?;
        if harness == Harness::Claude {
            let hooks = connect::add_hooks(None, Path::new(OYEZ), harness, &profile.resume_template())?;
            std::fs::write(profile.file(), hooks).map_err(said("Claude Code's settings.json"))?;
        } else {
            profile.connect(Path::new(OYEZ), &backups)?;
        }
    }
    // What connecting kept to undo itself is this Mac's, not a format a release reads.
    match std::fs::remove_dir_all(&backups) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(said("backups")(e)),
        _ => Ok(()),
    }
}

/// The samples in `dir`, read with today's code.
pub fn read(dir: &Path) -> Result<Samples, String> {
    let text = |file: &Path| std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()));
    let (app, vault, home) = (dir.join("app"), dir.join("vault"), dir.join("home"));
    let board = vault.join("boards").join(BOARD);
    let task_file = Task::load(&board.join(format!("{TASK}.md"))).map_err(said("the task"))?;
    let checks_file = text(&checks::path(&vault, &task()))?;
    let checks = crate::json::Json::parse(&checks_file)
        .map_err(said("checks"))
        .and_then(|json| Checks::from_json(&json).map_err(said("checks")))?;
    let agents = connect::profiles(&home)
        .into_iter()
        .map(|profile| Ok((profile.harness.name().to_string(), profile.state(Path::new(OYEZ))?)))
        .collect::<Result<_, String>>()?;
    Ok(Samples {
        settings: settings::load(&app.join("settings.json")).map_err(said("settings.json"))?,
        clones: task_folder::load_clones(&app.join("repos.json")).map_err(said("repos.json"))?,
        trust: hook_trust::load(&vault).map_err(said("hooks-trusted.json"))?,
        windows: windows::load(&vault).map_err(said("windows.json"))?,
        recent: goto::load_recent(&vault),
        greeted: you::kept(&vault, HOST),
        space: space_file::load(&vault, &task()).map_err(said("the space"))?,
        kept: kept::load(&vault, &task()).map_err(said("kept"))?,
        marks: looked::load(&vault, &task()).map_err(said("looked"))?,
        checks,
        board: BoardConfig::from_raw(&text(&board.join("board.yml"))?).map_err(said("board.yml"))?,
        repos: Repos::from_raw(&text(&vault.join(repos_file::FILE))?).map_err(said("repos.yml"))?,
        task: seen(&task_file),
        agents,
    })
}

/// An error said with the file it came from.
fn said<E: std::fmt::Display>(file: &str) -> impl FnOnce(E) -> String + '_ {
    move |e| format!("{file}: {e}")
}

fn seen(task: &Task) -> Seen {
    Seen {
        title: task.title().map(String::from),
        status: task.status().map(String::from),
        assignee: task.assignee().map(String::from),
        created: task.created().map(String::from),
        repos: task.repos().into_iter().map(String::from).collect(),
        spec: task.section_named("Spec").map(|spec| spec.trim().to_string()),
    }
}

//! Lifecycle hooks (decisions.md §11, `docs/plans/lifecycle-hooks.md`): the commands a board runs
//! when a task lands in a column, once per repo of the task, hook by hook, stopping at the first
//! failure. Each runs to its end or its timeout; only the tail of its output is kept.

use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::board::{BoardConfig, Hook};
use crate::machine::Machine;
use crate::task::TaskId;
use crate::task_folder;

/// The longest a hook runs before it is stopped, and fails: a hook is a command that finishes.
pub const TIMEOUT: Duration = Duration::from_secs(10 * 60);

/// What is kept of a hook's output: its last lines, within so many bytes.
pub const TAIL_LINES: usize = 40;
pub const TAIL_BYTES: usize = 16 * 1024;

/// Where a hook runs: a repo's worktree (`REPO` its name), or the task's folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub dir: PathBuf,
    pub repo: Option<String>,
}

/// One hook, in one place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub command: String,
    /// What `board.yml` names it (`merge into main`), when it does.
    pub name: Option<String>,
    pub place: Place,
}

/// How a hook went.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Ok,
    /// Its exit code; `None` when a signal ended it.
    Failed(Option<i32>),
    TimedOut,
    /// It could not start, and why.
    NotStarted(String),
    /// An earlier one failed.
    NotRun,
}

/// A hook run: how it went, how long it took, the tail of its output.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ran {
    pub step: Step,
    pub outcome: Outcome,
    pub duration: Duration,
    pub tail: String,
}

/// How hooks run: a shell and what it is given before the command (`-l -c`), the task's
/// environment, and the timeout.
#[derive(Clone, Debug)]
pub struct Runner {
    pub shell: PathBuf,
    pub shell_args: Vec<String>,
    pub env: Vec<(String, String)>,
    pub timeout: Duration,
}

/// The hooks a column runs: its board's, when the board says (`[]` is saying none), else the
/// app's defaults'.
pub fn hooks_for(board: &BoardConfig, defaults: Option<&BoardConfig>, status: &str) -> Vec<Hook> {
    let said = |config: &BoardConfig| {
        config.on_status.iter().find(|(column, _)| column == status).map(|(_, hooks)| hooks.clone())
    };
    said(board).or_else(|| defaults.and_then(said)).unwrap_or_default()
}

/// Where a task's hooks run: each repo's worktree, by the task folder's plan; the task's folder
/// when it has none. A repo with no clone on this Mac has no worktree, so no place.
pub fn places(plan: &crate::task_folder::Plan) -> Vec<Place> {
    let worktrees = plan.worktrees.iter().map(|worktree| Place {
        dir: worktree.path.clone(),
        repo: worktree.path.file_name().map(|name| name.to_string_lossy().into_owned()),
    });
    let places: Vec<Place> = worktrees.collect();
    if places.is_empty() { vec![Place { dir: plan.dir.clone(), repo: None }] } else { places }
}

/// The steps for `hooks` in `places`: hook by hook, each in every place, so every repo's tests
/// run before any repo's push.
pub fn steps(hooks: &[Hook], places: &[Place]) -> Vec<Step> {
    hooks
        .iter()
        .flat_map(|hook| {
            places.iter().map(|place| Step { command: hook.cmd.clone(), name: hook.name.clone(), place: place.clone() })
        })
        .collect()
}

/// The last `TAIL_LINES` lines of `output`, within `TAIL_BYTES`, as text: as a terminal shows it
/// (`plain`), what results and agents read.
pub fn tail(output: &[u8]) -> String {
    let text = plain(&String::from_utf8_lossy(output));
    let lines: Vec<&str> = text.trim_end_matches('\n').lines().collect();
    let mut kept = lines[lines.len().saturating_sub(TAIL_LINES)..].join("\n");
    if kept.len() > TAIL_BYTES {
        let cut = (kept.len() - TAIL_BYTES..kept.len()).find(|at| kept.is_char_boundary(*at)).unwrap_or(kept.len());
        kept.drain(..cut);
    }
    kept
}

/// What a terminal's output says as text: its escapes (colours, titles, the cursor's moves) left
/// out, a line written over after a carriage return (a progress bar) only as it was left.
pub fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    // Where the line being written starts in `out`: a carriage return writes over it.
    let mut line = 0;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\x1b' => match chars.next() {
                // A control sequence: its parameters, up to its final byte.
                Some('[') => while chars.next().is_some_and(|c| !('\x40'..='\x7e').contains(&c)) {},
                // A string (a title, a link, a folder): up to its bell or its string terminator.
                Some(']' | 'P' | '_' | '^') => {
                    while let Some(c) = chars.next() {
                        if c == '\x07' || (c == '\x1b' && chars.next_if_eq(&'\\').is_some()) {
                            break;
                        }
                    }
                }
                // A character set chosen: its one byte more.
                Some('(' | ')' | '*' | '+') => {
                    chars.next();
                }
                _ => {}
            },
            '\r' if chars.peek() == Some(&'\n') => {}
            '\r' => out.truncate(line),
            '\n' => {
                out.push('\n');
                line = out.len();
            }
            c if c.is_control() && c != '\t' => {}
            c => out.push(c),
        }
    }
    out
}

/// Runs `steps` in order, `told` after each, stopping at the first that does not go ok: the rest
/// are said not run.
pub fn run_all(steps: Vec<Step>, runner: &Runner, mut told: impl FnMut(&Ran)) -> Vec<Ran> {
    let mut ran: Vec<Ran> = Vec::with_capacity(steps.len());
    for step in steps {
        if ran.iter().any(|done| done.outcome != Outcome::Ok) {
            ran.push(Ran { step, outcome: Outcome::NotRun, duration: Duration::ZERO, tail: String::new() });
            continue;
        }
        let done = run_one(step, runner);
        told(&done);
        ran.push(done);
    }
    ran
}

/// The most of a hook's output held while it runs, from which its tail is taken.
const HELD: usize = 4 * TAIL_BYTES;

/// How long a hook's output is waited for once it has exited: a job it left holding its output
/// does not hold the hooks up.
const OUTPUT_WAIT: Duration = Duration::from_secs(1);

/// What takes a hook's output as it comes, on its reader's thread.
pub type Out = std::sync::Arc<dyn Fn(&[u8]) + Send + Sync>;

/// Where a hook's output goes as it comes, besides its tail: a pane's terminal, so many columns
/// wide.
#[derive(Clone)]
pub struct Watch {
    pub columns: u16,
    pub out: Out,
}

/// How wide a hook's terminal is when no pane watches it.
const COLUMNS: u16 = 100;

/// Runs one hook to its end, or stops it (its whole process group) at the runner's timeout.
pub fn run_one(step: Step, runner: &Runner) -> Ran {
    run_watched(step, runner, None)
}

/// As `run_one`, its output written to `watch` as it comes. It writes to a terminal of its own, as
/// in a pane (its colours, a progress bar drawn in place), with no input: one that asks has no
/// answer, and no terminal of its own to ask from, so it fails rather than waits.
pub fn run_watched(step: Step, runner: &Runner, watch: Option<&Watch>) -> Ran {
    use std::io::Read;
    use std::os::unix::process::CommandExt;
    use std::process::{Command, Stdio};
    use std::sync::{Arc, Mutex, mpsc};
    let started = std::time::Instant::now();
    let done = |step, outcome, tail| Ran { step, outcome, duration: started.elapsed(), tail };
    let dir = &step.place.dir;
    if !dir.is_dir() {
        let why = format!("{} is not there", dir.display());
        return done(step, Outcome::NotStarted(why), String::new());
    }
    let columns = watch.map_or(COLUMNS, |watch| watch.columns);
    let (reading, writing) = match crate::process::terminal(columns) {
        Ok(terminal) => terminal,
        Err(e) => return done(step, Outcome::NotStarted(format!("cannot make it a terminal: {e}")), String::new()),
    };
    let (out, err) = match (writing.try_clone(), writing.try_clone()) {
        (Ok(out), Ok(err)) => (out, err),
        (Err(e), _) | (_, Err(e)) => {
            return done(step, Outcome::NotStarted(format!("cannot make it a terminal: {e}")), String::new());
        }
    };
    drop(writing);
    let mut command = Command::new(&runner.shell);
    command
        .args(&runner.shell_args)
        .arg(&step.command)
        .current_dir(dir)
        // A pane's identity, inherited by what runs the hook (`oyez task move` from a pane), is
        // never the hook's: it gets the secret its run is handed, or none (decisions.md §10).
        .env_remove(crate::callers::SECRET_ENV)
        .env_remove(crate::socket::PANE_ENV)
        // A terminal that draws colours, and nothing paged: no one is there to page.
        .env("TERM", "xterm-256color")
        .env("PAGER", "cat")
        .env("GIT_PAGER", "cat")
        .envs(runner.env.iter().map(|(name, value)| (name, value)))
        .stdin(Stdio::null())
        .stdout(Stdio::from(out))
        .stderr(Stdio::from(err))
        // A group of its own: stopping it stops all it started.
        .process_group(0);
    if let Some(repo) = &step.place.repo {
        command.env("REPO", repo);
    }
    let spawned = crate::process::spawn(&mut command);
    // The terminal's other end is the hook's alone: once it and all it started are gone, its
    // output ends.
    drop(command);
    let mut child = match spawned {
        Ok(child) => child,
        Err(e) => {
            let why = format!("cannot start {} in {}: {e}", runner.shell.display(), dir.display());
            return done(step, Outcome::NotStarted(why), String::new());
        }
    };
    // Its output, as it comes, watched; the last of it held.
    let held = Arc::new(Mutex::new(std::collections::VecDeque::<u8>::new()));
    let (read_all, reader_done) = mpsc::channel();
    {
        let (held, watch) = (held.clone(), watch.cloned());
        let mut reading = reading;
        std::thread::spawn(move || {
            let mut chunk = [0u8; 8192];
            // A terminal whose other end is closed says so as an error: its end.
            while let Ok(read @ 1..) = reading.read(&mut chunk) {
                if let Some(watch) = &watch {
                    (watch.out)(&chunk[..read]);
                }
                let mut held = held.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
                held.extend(&chunk[..read]);
                let over = held.len().saturating_sub(HELD);
                held.drain(..over);
            }
            let _ = read_all.send(());
        });
    }
    let group = child.id();
    let (exited, exit) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = exited.send(child.wait());
    });
    let outcome = match exit.recv_timeout(runner.timeout) {
        Ok(Ok(status)) if status.success() => Outcome::Ok,
        Ok(Ok(status)) => Outcome::Failed(status.code()),
        Ok(Err(_)) => Outcome::Failed(None),
        Err(_) => {
            stop_group(group);
            let _ = exit.recv();
            Outcome::TimedOut
        }
    };
    // What it left running in its group goes with it, so its output ends.
    stop_group(group);
    let _ = reader_done.recv_timeout(OUTPUT_WAIT);
    let output: Vec<u8> = held.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).iter().copied().collect();
    done(step, outcome, tail(&output))
}

/// Stops a process group at once; one already gone is nothing to stop.
fn stop_group(group: u32) {
    const SIGKILL: i32 = 9;
    unsafe extern "C" {
        fn killpg(group: i32, signal: i32) -> i32;
    }
    if let Ok(group) = i32::try_from(group) {
        // SAFETY: a signal to the process group this runner made for the hook.
        unsafe { killpg(group, SIGKILL) };
    }
}

/// The app's default hooks (`hooks.yml` in oyez's folder, the same `hooks:` block as a
/// board's): none when there is no such file.
pub fn load_defaults(path: &std::path::Path) -> Result<Option<BoardConfig>, String> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("cannot read {}: {e}", path.display())),
    };
    BoardConfig::from_raw(&text).map(Some).map_err(|e| format!("{}: {e}", path.display()))
}

/// The hooks `status` runs on this Mac (`hooks_for`), the app's defaults read from `defaults`;
/// and, when they cannot be read, why, the board's own hooks still said. Disk: off the UI thread.
pub fn column_hooks(defaults: &Path, board: &BoardConfig, status: &str) -> (Vec<Hook>, Option<String>) {
    let defaults = load_defaults(defaults);
    let trouble = defaults.as_ref().err().map(|why| format!("the app's default hooks are not read: {why}"));
    (hooks_for(board, defaults.ok().flatten().as_ref(), status), trouble)
}

/// A column's hooks to run for a task: what was entered, and what to know off the UI thread.
pub struct Run {
    pub board: String,
    pub task: TaskId,
    pub status: String,
    pub config: BoardConfig,
    pub repos: Vec<String>,
}

/// A column's hooks for a task, ready to run one by one: where it works made first, as opening its
/// space makes it (its folder, a worktree per repo this Mac has a clone of).
pub struct Prepared {
    pub hooks: Vec<Hook>,
    pub places: Vec<Place>,
    /// How they run: `None` when this Mac has no shell to run them in.
    pub runner: Option<Runner>,
    /// What to say before any runs: unreadable defaults.
    pub trouble: Option<String>,
}

impl Prepared {
    /// Runs hook `at`, in every place, stopping at the first failure: how each went. Blocks while
    /// it runs (up to `TIMEOUT` a place): on a thread of its own.
    pub fn run_hook(&self, at: usize) -> Vec<Ran> {
        self.run_hook_with(at, &[], None)
    }

    /// As `run_hook`, its programs handed `handed` too: what is this run's alone (its secret).
    /// Watched, it is written there as its pane shows it (`hook_run`): its heading, then in each
    /// place its command, its output as it comes and how it ended; a line's gap after it passed.
    pub fn run_hook_with(&self, at: usize, handed: &[(String, String)], watch: Option<&Watch>) -> Vec<Ran> {
        let Some(hook) = self.hooks.get(at) else { return Vec::new() };
        let say = |text: &str| {
            if let Some(watch) = watch {
                (watch.out)(text.as_bytes());
            }
        };
        let title = hook.title();
        say(&crate::hook_run::heading(at + 1, self.hooks.len(), &title));
        let Some(runner) = &self.runner else {
            // No shell: it could not start, and never passes for having run nowhere.
            let ran = not_started(hook, "this Mac has no shell to run hooks in");
            say(&crate::hook_run::ended(&title, &ran));
            return vec![ran];
        };
        let mut runner = runner.clone();
        runner.env.extend_from_slice(handed);
        let several = self.places.len() > 1;
        let columns = watch.map_or(COLUMNS, |watch| watch.columns).into();
        let mut ran: Vec<Ran> = Vec::with_capacity(self.places.len());
        for step in steps(std::slice::from_ref(hook), &self.places) {
            // The first failure stops the rest.
            if ran.iter().any(|done| done.outcome != Outcome::Ok) {
                ran.push(Ran { step, outcome: Outcome::NotRun, duration: Duration::ZERO, tail: String::new() });
                continue;
            }
            let repo = step.place.repo.as_deref().filter(|_| several);
            say(&crate::hook_run::command(&step.command, repo, columns));
            let done = run_watched(step.clone(), &runner, watch);
            say(&crate::hook_run::ended(&title, &done));
            ran.push(done);
        }
        if ran.iter().all(|done| done.outcome == Outcome::Ok) {
            say(crate::hook_run::GAP);
        }
        ran
    }
}

/// A hook that could not run at all, and why: what a move it would stop says.
pub fn not_started(hook: &Hook, why: &str) -> Ran {
    let place = Place { dir: PathBuf::new(), repo: None };
    let step = Step { command: hook.cmd.clone(), name: hook.name.clone(), place };
    Ran { step, outcome: Outcome::NotStarted(why.to_string()), duration: Duration::ZERO, tail: String::new() }
}

/// `run`'s hooks, prepared where the task works, with its environment, in this Mac's login shell
/// (decisions.md §11): disk and git, off the UI thread.
pub fn prepare(root: &Path, machine: &Machine, run: &Run) -> Prepared {
    let (hooks, trouble) = column_hooks(&machine.hook_defaults, &run.config, &run.status);
    if hooks.is_empty() {
        return Prepared { hooks, places: Vec::new(), runner: None, trouble };
    }
    let (plan, _, _) = task_folder::make(root, machine, &run.board, &run.task, &run.repos);
    let runner = machine.hooks_shell.split_first().map(|(shell, shell_args)| Runner {
        shell: PathBuf::from(shell),
        shell_args: shell_args.to_vec(),
        env: task_folder::env(root, &run.board, &run.task, &plan).into_iter().collect(),
        timeout: TIMEOUT,
    });
    Prepared { hooks, places: places(&plan), runner, trouble }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The commands of `hooks`, in order.
    fn cmds(hooks: Vec<Hook>) -> Vec<String> {
        hooks.into_iter().map(|hook| hook.cmd).collect()
    }

    fn board(yaml: &str) -> BoardConfig {
        BoardConfig::from_raw(yaml).unwrap()
    }

    #[test]
    fn a_column_runs_its_board_s_hooks_else_the_app_s() {
        let defaults = board("hooks:\n  on_status:\n    in-progress: [\"git fetch\"]\n    review: [\"cargo test\"]\n");
        let own = board(
            "columns: [todo, in-progress, review, done]\nhooks:\n  on_status:\n    in-progress: [\"make\", \"make check\"]\n    review: []\n",
        );
        assert_eq!(cmds(hooks_for(&own, Some(&defaults), "in-progress")), ["make", "make check"]);
        assert!(hooks_for(&own, Some(&defaults), "review").is_empty(), "[] says none");
        assert!(hooks_for(&own, Some(&defaults), "todo").is_empty());
        let silent = board("columns: [todo, in-progress, review, done]\n");
        assert_eq!(cmds(hooks_for(&silent, Some(&defaults), "in-progress")), ["git fetch"], "the app's default");
        assert!(hooks_for(&silent, None, "in-progress").is_empty());
    }

    #[test]
    fn the_app_s_defaults_are_read_from_their_own_file() {
        let dir = std::env::temp_dir().join(format!("oyez-hooks-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(load_defaults(&dir.join("none.yml")), Ok(None));
        std::fs::write(dir.join("hooks.yml"), "hooks:\n  on_status:\n    review: [\"cargo test\"]\n").unwrap();
        let defaults = load_defaults(&dir.join("hooks.yml")).unwrap().expect("read");
        assert_eq!(cmds(hooks_for(&defaults, None, "review")), ["cargo test"]);
        std::fs::write(dir.join("bad.yml"), "hooks: [nope\n").unwrap();
        assert!(load_defaults(&dir.join("bad.yml")).is_err_and(|why| why.contains("bad.yml")));
        // A column's hooks on this Mac: the defaults where the board says none, and what could
        // not be read said, the board's own still run.
        let own = board("hooks:\n  on_status:\n    done: [\"git push\"]\n");
        assert_eq!(column_hooks(&dir.join("hooks.yml"), &own, "review"), (vec![hook("cargo test")], None));
        let (hooks, trouble) = column_hooks(&dir.join("bad.yml"), &own, "done");
        assert_eq!(hooks, [hook("git push")]);
        assert!(trouble.is_some_and(|why| why.starts_with("the app's default hooks are not read: ")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn hook(cmd: &str) -> Hook {
        Hook { name: None, cmd: cmd.into() }
    }

    #[test]
    fn hooks_run_in_each_repo_s_worktree_else_in_the_task_s_folder() {
        use crate::task::TaskId;
        use crate::task_folder::{Clones, plan};
        let task = TaskId::parse("fix-auth").unwrap();
        let mut clones = Clones::new();
        clones.insert("github.com/org/api".into(), "/src/api".into());
        let two = plan(Path::new("/w"), "b", &task, &["github.com/org/api", "github.com/org/web"], &clones);
        let where_: Vec<(PathBuf, Option<String>)> = places(&two).into_iter().map(|p| (p.dir, p.repo)).collect();
        assert_eq!(where_, [(PathBuf::from("/w/b/fix-auth/api"), Some("api".to_string()))], "web has no clone here");
        let none = plan(Path::new("/w"), "b", &task, &[], &clones);
        assert_eq!(places(&none), [Place { dir: "/w/b/fix-auth".into(), repo: None }]);
    }

    #[test]
    fn hooks_run_hook_by_hook_in_every_place() {
        let places = [
            Place { dir: "/w/api".into(), repo: Some("api".into()) },
            Place { dir: "/w/web".into(), repo: Some("web".into()) },
        ];
        let plain = |cmd: &str| Hook { name: None, cmd: cmd.into() };
        let steps = steps(&[plain("cargo test"), plain("gh pr create")], &places);
        let said: Vec<(&str, &str)> =
            steps.iter().map(|s| (s.command.as_str(), s.place.repo.as_deref().unwrap())).collect();
        assert_eq!(
            said,
            [("cargo test", "api"), ("cargo test", "web"), ("gh pr create", "api"), ("gh pr create", "web")]
        );
    }

    #[test]
    fn a_terminal_s_output_reads_as_the_text_it_shows() {
        assert_eq!(plain("\x1b[1m\x1b[32mCompiling\x1b[0m oyez\r\n"), "Compiling oyez\n", "colours");
        assert_eq!(plain("Building [=> ] 1/3\rBuilding [==>] 3/3\r\ndone"), "Building [==>] 3/3\ndone", "a bar");
        assert_eq!(plain("\x1b]0;title\x07a\x1b]8;;https://x\x1b\\b\x1b]8;;\x1b\\"), "ab", "titles, links");
        assert_eq!(plain("\x1b(Ba\tb\x07\x1b[2K\x1b[1Gc"), "a\tbc", "a charset, a bell, a line cleared");
        assert_eq!(plain("one\ntwo\r"), "one\n", "a line left empty");
    }

    #[test]
    fn only_the_tail_of_a_hook_s_output_is_kept() {
        let output: String = (1..=100).map(|n| format!("line {n}\n")).collect();
        let kept = tail(output.as_bytes());
        assert_eq!(kept.lines().count(), TAIL_LINES);
        assert!(kept.starts_with("line 61\n") && kept.ends_with("line 100"), "{kept}");
        let long = format!("{}\nlast", "x".repeat(100_000));
        let kept = tail(long.as_bytes());
        assert!(kept.len() <= TAIL_BYTES && kept.ends_with("last"));
        assert_eq!(tail(b"caf\xc3"), "caf\u{fffd}", "bytes that are not text are said so");
        assert_eq!(tail(b""), "");
    }
}

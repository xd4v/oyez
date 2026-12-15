//! A column's run of hooks as its pane shows it (decisions.md §9, `mockups/oyez-hooks-pane.html`):
//! the lines oyez writes into its terminal, around each hook's own output, and what its foot says.
//! Written as `oyez setup` writes (§6): each line oyez writes marked by a violet bar, a step's name
//! and how it ended in violet text (§16: violet means automation), a failure in coral.

use std::time::Duration;

use crate::hooks::{Outcome, Ran};
use crate::ink::{AUTOMATION, FAILED, RESET, SECONDARY, fg};

/// The bar that marks a line oyez wrote.
const BAR: &str = "\u{258d}";

/// A step's heading: `▍ 2 of 6 · check`.
pub fn heading(number: usize, count: usize, title: &str) -> String {
    violet(&format!("{number} of {count} \u{b7} {title}"))
}

/// The command under its heading, quieter: `▍ cargo xtask check --since main`, after its repo
/// when the hook runs in several (`▍ api · cargo test`). Its first line, cut to fit `columns`:
/// the whole of it is in `board.yml`, and in the confirmation before it runs.
pub fn command(cmd: &str, repo: Option<&str>, columns: usize) -> String {
    let said = match repo {
        Some(repo) => format!("{repo} \u{b7} {}", cmd.trim()),
        None => cmd.trim().to_string(),
    };
    let room = columns.saturating_sub(2).max(1);
    let first = said.lines().next().unwrap_or_default();
    let more = first.len() < said.len();
    let fits = first.chars().count() <= room && !more;
    let shown = match fits {
        true => first.to_string(),
        false => first.chars().take(room - 1).chain(['\u{2026}']).collect(),
    };
    format!("{}{BAR}{RESET} {}{shown}{RESET}\r\n", fg(AUTOMATION), fg(SECONDARY))
}

/// How a step ended: `▍ ✓ check · 41s` in violet, `▍ × check failed · exit 101 · 53s` in coral
/// after the bar; where, when it runs in several repos (`✓ check in api · 12s`).
pub fn ended(title: &str, ran: &Ran) -> String {
    let in_repo = |words: String| match &ran.step.place.repo {
        Some(repo) => format!("{words} in {repo}"),
        None => words,
    };
    match &ran.outcome {
        Outcome::Ok => {
            violet(&format!("\u{2713} {} \u{b7} {}", in_repo(title.to_string()), crate::date::clock(ran.duration)))
        }
        // Never run: it has no end to say.
        Outcome::NotRun => String::new(),
        Outcome::Failed(_) => {
            let failed = crate::moving::failed_words(title, ran);
            coral(&format!("\u{d7} {failed} \u{b7} {}", crate::moving::ended_words(ran)))
        }
        Outcome::TimedOut | Outcome::NotStarted(_) => {
            coral(&format!("\u{d7} {}", crate::moving::failed_words(title, ran)))
        }
    }
}

/// After a failure, the steps it left: `▍ not run: push, install`; none left, nothing.
pub fn not_run(titles: &[String]) -> String {
    if titles.is_empty() {
        return String::new();
    }
    format!("{}{BAR}{RESET} {}not run: {}{RESET}\r\n", fg(AUTOMATION), fg(SECONDARY), titles.join(", "))
}

/// A failed step run again, under its failure: `▍ retry from check`, after a line's gap.
pub fn retry(title: &str) -> String {
    format!("\r\n{}", violet(&format!("retry from {title}")))
}

/// What a failed hook's agent is sent (`send to <agent> ⌘L`): the hook, how it ended (`failed
/// (exit 1 · 2.0s)`), where the task went, then its output.
pub fn message(cmd: &str, how: &str, to: &str, back: Option<&str>, output: &str) -> String {
    let back = back.map(|back| format!(", so it went back to {back}")).unwrap_or_default();
    format!("The hook `{cmd}` {how} when this task moved to {to}{back}. Its output ends:\n\n{output}")
}

/// What `copy` gives of a failed hook: what failed, its command, its output, as one block.
pub fn copied(failed: &str, cmd: &str, output: &str) -> String {
    format!("{failed}\n$ {cmd}\n\n{output}")
}

/// Between one step's end and the next step's heading.
pub const GAP: &str = "\r\n";

/// Its foot while it runs: where the task goes, and what is left after the step running
/// (`moving to done · 3 more: push, install, clean`).
pub fn running_foot(to: &str, rest: &[String]) -> String {
    match rest {
        [] => format!("moving to {to}"),
        _ => format!("moving to {to} \u{b7} {} more: {}", rest.len(), rest.join(", ")),
    }
}

/// Its foot once every step passed: `in done · all 6 passed · 2m 37s`.
pub fn passed_foot(to: &str, count: usize, took: Duration) -> String {
    let passed = match count {
        1 => "passed".to_string(),
        _ => format!("all {count} passed"),
    };
    format!("in {to} \u{b7} {passed} \u{b7} {}", crate::date::clock(took))
}

/// Its foot once the rest were cancelled, asked about: `in done · the rest not run`.
pub fn cancelled_foot(to: &str) -> String {
    format!("in {to} \u{b7} the rest not run")
}

/// Its foot once a step failed: where the task is, `back in review` when the failure took it
/// back, else `in done` (moved on since, or nowhere to go back to).
pub fn failed_foot(to: &str, back: Option<&str>) -> String {
    match back {
        Some(back) => format!("back in {back}"),
        None => format!("in {to}"),
    }
}

/// The line a run oyez quit in the middle of ends on: `▍ × check stopped when oyez quit`.
pub fn quit(title: &str) -> String {
    coral(&format!("\u{d7} {}", quit_words(title)))
}

/// What a hook oyez quit in the middle of says: `check stopped when oyez quit`.
pub fn quit_words(title: &str) -> String {
    format!("{title} stopped when oyez quit")
}

/// Its foot once oyez quit in the middle of it: `in done · stopped when oyez quit`.
pub fn quit_foot(to: &str) -> String {
    format!("in {to} \u{b7} stopped when oyez quit")
}

/// A run kept when oyez quits, failed or cut short, to come back with its task: what its pane
/// showed and its foot, what `copy` and `send` give, and the move to retry (from hook `at`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Kept {
    pub board: String,
    /// The task's title, as a confirmation says it.
    pub title: String,
    pub from: String,
    pub to: String,
    pub at: usize,
    /// The column the failure took the task back to.
    pub back: Option<String>,
    /// The hook that failed, by its name.
    pub hook: String,
    /// What failed: `check failed`.
    pub failed: String,
    pub foot: String,
    pub copy: String,
    pub message: String,
    pub output: Vec<u8>,
}

/// The most of a run's output kept: its last lines, within so many bytes.
pub const KEPT_BYTES: usize = 1024 * 1024;

/// Where a task's run is kept: beside its panes' histories, so it goes with them.
const KEPT_NAME: &str = "hooks";

impl Kept {
    pub fn to_json(&self) -> crate::json::Json {
        use crate::json::Json;
        Json::object([
            ("board", Json::str(&self.board)),
            ("title", Json::str(&self.title)),
            ("from", Json::str(&self.from)),
            ("to", Json::str(&self.to)),
            ("at", Json::Int(self.at as i64)),
            ("back", Json::opt_str(self.back.as_deref())),
            ("hook", Json::str(&self.hook)),
            ("failed", Json::str(&self.failed)),
            ("foot", Json::str(&self.foot)),
            ("copy", Json::str(&self.copy)),
            ("message", Json::str(&self.message)),
            ("output", Json::str(crate::base64::encode(&self.output))),
        ])
    }

    /// Read back; `None` when it is not a kept run (a newer oyez's, or broken).
    pub fn from_json(json: &crate::json::Json) -> Option<Kept> {
        let text = |key: &str| json.get(key).and_then(crate::json::Json::as_str).map(String::from);
        Some(Kept {
            board: text("board")?,
            title: text("title")?,
            from: text("from")?,
            to: text("to")?,
            at: usize::try_from(json.get("at")?.as_i64()?).ok()?,
            back: text("back"),
            hook: text("hook")?,
            failed: text("failed")?,
            foot: text("foot")?,
            copy: text("copy")?,
            message: text("message")?,
            output: crate::base64::decode(text("output")?.as_bytes())?,
        })
    }
}

/// A terminal's history, its last lines within `KEPT_BYTES`: cut where a line starts.
pub fn bounded(history: &[u8]) -> Vec<u8> {
    if history.len() <= KEPT_BYTES {
        return history.to_vec();
    }
    let from = history.len() - KEPT_BYTES;
    let start = history[from..].iter().position(|byte| *byte == b'\n').map_or(from, |at| from + at + 1);
    history[start..].to_vec()
}

/// Keeps `kept` as the task's run, in its histories' folder (`histories::dir`), readable only
/// by you: a terminal shows secrets.
pub fn keep(dir: &std::path::Path, kept: &Kept) -> std::io::Result<()> {
    crate::histories::make_dir(dir)?;
    crate::histories::write_only_yours(&dir.join(KEPT_NAME), kept.to_json().to_string().as_bytes())
}

/// Every run the vault at `vault` kept, by task, each read once: taken, it is no longer kept
/// (kept again if it is still there when oyez next quits). One that cannot be read is said, by
/// its task, with what to do (moving it again runs them), and let go.
pub fn take_all(support: &std::path::Path, vault: &std::path::Path) -> (Vec<(crate::task::TaskId, Kept)>, Vec<String>) {
    let (mut taken, mut trouble) = (Vec::new(), Vec::new());
    let Ok(tasks) = std::fs::read_dir(crate::histories::vault_dir(support, vault)) else { return (taken, trouble) };
    for entry in tasks.flatten() {
        let path = entry.path().join(KEPT_NAME);
        let name = entry.file_name().to_string_lossy().into_owned();
        let lost =
            || say!("The hooks {name} ran before oyez quit could not be shown again: move it again to run them.");
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(_) => {
                trouble.push(lost());
                continue;
            }
        };
        // Not let go, it comes back once more next launch: nothing of it is yours to do.
        let _ = std::fs::remove_file(&path);
        let task = crate::task::TaskId::parse(&name).ok();
        match (task, crate::json::Json::parse(&text).ok().and_then(|json| Kept::from_json(&json))) {
            (Some(task), Some(kept)) => taken.push((task, kept)),
            _ => trouble.push(lost()),
        }
    }
    (taken, trouble)
}

fn violet(words: &str) -> String {
    format!("{}{BAR} {words}{RESET}\r\n", fg(AUTOMATION))
}

fn coral(words: &str) -> String {
    format!("{}{BAR}{RESET} {}{words}{RESET}\r\n", fg(AUTOMATION), fg(FAILED))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hooks::{Place, Step};

    /// What a line shows, its colours left out.
    fn shown(line: &str) -> String {
        crate::histories::plain(line)
    }

    fn ran(outcome: Outcome, repo: Option<&str>, secs: u64) -> Ran {
        let place = Place { dir: "/w".into(), repo: repo.map(String::from) };
        let step = Step { command: "cargo test".into(), name: Some("check".into()), place };
        Ran { step, outcome, duration: Duration::from_secs(secs), tail: String::new() }
    }

    #[test]
    fn a_step_is_headed_by_its_place_and_name_in_violet_its_command_under_it_quieter() {
        let heading = heading(2, 6, "check");
        assert_eq!(shown(&heading), "\u{258d} 2 of 6 \u{b7} check\n");
        assert!(heading.starts_with(&fg(AUTOMATION)), "the whole line violet: {heading:?}");
        let command = command("cargo xtask check --since main", None, 80);
        assert_eq!(shown(&command), "\u{258d} cargo xtask check --since main\n");
        assert!(command.starts_with(&format!("{}\u{258d}{RESET} {}", fg(AUTOMATION), fg(SECONDARY))));
        assert_eq!(shown(&super::command("cargo test", Some("api"), 80)), "\u{258d} api \u{b7} cargo test\n");
    }

    #[test]
    fn a_long_command_is_cut_to_the_pane_and_one_of_several_lines_to_its_first() {
        let long = "x".repeat(100);
        let cut = shown(&command(&long, None, 20));
        assert_eq!(cut, format!("\u{258d} {}\u{2026}\n", "x".repeat(17)));
        assert_eq!(cut.trim_end().chars().count(), 20, "as wide as the pane");
        assert_eq!(shown(&command("n=0\nexit 4\n", None, 80)), "\u{258d} n=0\u{2026}\n", "more lines");
        assert_eq!(shown(&command("12345678", None, 10)), "\u{258d} 12345678\n", "just fits");
    }

    #[test]
    fn a_step_ends_on_its_tick_in_violet_or_its_failure_in_coral() {
        let passed = ended("check", &ran(Outcome::Ok, None, 41));
        assert_eq!(shown(&passed), "\u{258d} \u{2713} check \u{b7} 41s\n");
        assert!(passed.starts_with(&fg(AUTOMATION)));
        assert_eq!(
            shown(&ended("check", &ran(Outcome::Ok, Some("api"), 3))),
            "\u{258d} \u{2713} check in api \u{b7} 3.0s\n"
        );
        let failed = ended("check", &ran(Outcome::Failed(Some(101)), None, 53));
        assert_eq!(shown(&failed), "\u{258d} \u{d7} check failed \u{b7} exit 101 \u{b7} 53s\n");
        assert!(failed.contains(&format!("{}\u{d7} check failed", fg(FAILED))), "coral: {failed:?}");
        assert_eq!(
            shown(&ended("check", &ran(Outcome::Failed(Some(1)), Some("web"), 2))),
            "\u{258d} \u{d7} check failed in web \u{b7} exit 1 \u{b7} 2.0s\n"
        );
        assert_eq!(
            shown(&ended("check", &ran(Outcome::TimedOut, None, 600))),
            "\u{258d} \u{d7} check was stopped after 10 minutes\n"
        );
        assert_eq!(
            shown(&ended("check", &ran(Outcome::NotStarted("no shell".into()), None, 0))),
            "\u{258d} \u{d7} check could not start: no shell\n"
        );
    }

    #[test]
    fn a_failure_is_sent_and_copied_with_its_command_and_its_output() {
        let sent = message("cargo test", "failed (exit 1 \u{b7} 2.0s)", "done", Some("review"), "1 failed");
        assert_eq!(
            sent,
            "The hook `cargo test` failed (exit 1 \u{b7} 2.0s) when this task moved to done, so it went back to review. Its output ends:\n\n1 failed"
        );
        assert!(message("push", "was stopped as oyez quit", "done", None, "").contains("moved to done. Its"));
        assert_eq!(copied("check failed", "cargo test", "out"), "check failed\n$ cargo test\n\nout");
        assert_eq!(ended("check", &ran(Outcome::NotRun, None, 0)), "", "never run: no end");
    }

    #[test]
    fn what_a_failure_left_is_said_then_a_retry_goes_on_under_it() {
        let left = ["push".to_string(), "install".to_string()];
        assert_eq!(shown(&not_run(&left)), "\u{258d} not run: push, install\n");
        assert_eq!(not_run(&[]), "", "the last step failed: nothing left");
        assert_eq!(shown(&retry("check")), "\n\u{258d} retry from check\n");
    }

    #[test]
    fn a_run_oyez_quit_in_the_middle_of_says_so() {
        assert_eq!(shown(&quit("check")), "\u{258d} \u{d7} check stopped when oyez quit\n");
        assert_eq!(quit_foot("done"), "in done \u{b7} stopped when oyez quit");
    }

    #[test]
    fn a_kept_run_reads_back_as_it_was_its_output_bounded_to_its_last_lines() {
        let kept = Kept {
            board: "oyez".into(),
            title: "Hooks in a pane".into(),
            from: "review".into(),
            to: "done".into(),
            at: 1,
            back: Some("review".into()),
            hook: "check".into(),
            failed: "check failed".into(),
            foot: "back in review".into(),
            copy: "check failed (exit 101 \u{b7} 53s)".into(),
            message: "The hook failed".into(),
            output: b"\x1b[32mok\x1b[0m\r\n\xff".to_vec(),
        };
        let json = crate::json::Json::parse(&kept.to_json().to_string()).unwrap();
        assert_eq!(Kept::from_json(&json), Some(kept.clone()));
        let none_back = Kept { back: None, ..kept };
        let json = crate::json::Json::parse(&none_back.to_json().to_string()).unwrap();
        assert_eq!(Kept::from_json(&json), Some(none_back));
        assert_eq!(Kept::from_json(&crate::json::Json::parse("{}").unwrap()), None);
        let long: Vec<u8> = (0..KEPT_BYTES / 4).flat_map(|n| format!("{:03}\r\n", n % 1000).into_bytes()).collect();
        let kept = bounded(&long);
        assert!(kept.len() <= KEPT_BYTES && long.ends_with(&kept), "its end");
        assert!(long[..long.len() - kept.len()].ends_with(b"\n"), "from a line's start");
        assert_eq!(bounded(b"short"), b"short");
    }

    #[test]
    fn a_kept_run_is_taken_once_beside_its_task_s_histories() {
        let support = std::env::temp_dir().join(format!("oyez-kept-runs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&support);
        let vault = std::path::Path::new("/Users/me/vault");
        let task = crate::task::TaskId::parse("fix-auth").unwrap();
        let dir = crate::histories::dir(&support, vault, &task);
        let kept = Kept { to: "done".into(), output: b"out".to_vec(), ..Kept::default() };
        keep(&dir, &kept).unwrap();
        crate::histories::keep(&dir, &[(0, b"a pane".to_vec())]).unwrap();
        assert_eq!(take_all(&support, vault), (vec![(task.clone(), kept)], vec![]), "its panes' histories beside it");
        assert_eq!(take_all(&support, vault), (vec![], vec![]), "taken once");
        assert_eq!(crate::histories::load(&dir).len(), 1, "the panes' left");
        assert_eq!(take_all(&support, std::path::Path::new("/elsewhere")), (vec![], vec![]));
        std::fs::write(dir.join(KEPT_NAME), "{broken").unwrap();
        let (taken, trouble) = take_all(&support, vault);
        assert!(taken.is_empty());
        let said = "The hooks fix-auth ran before oyez quit could not be shown again: move it again to run them.";
        assert_eq!(trouble, [said], "said, and let go");
        assert!(!dir.join(KEPT_NAME).exists());
        let _ = std::fs::remove_dir_all(&support);
    }

    #[test]
    fn its_foot_says_where_the_task_is_going_or_went_and_what_is_left() {
        let rest = ["push".to_string(), "install".to_string(), "clean".to_string()];
        assert_eq!(running_foot("done", &rest), "moving to done \u{b7} 3 more: push, install, clean");
        assert_eq!(running_foot("done", &[]), "moving to done", "the last step running");
        assert_eq!(passed_foot("done", 6, Duration::from_secs(157)), "in done \u{b7} all 6 passed \u{b7} 2m 37s");
        assert_eq!(passed_foot("review", 1, Duration::from_millis(3100)), "in review \u{b7} passed \u{b7} 3.1s");
        assert_eq!(failed_foot("done", Some("review")), "back in review");
        assert_eq!(failed_foot("done", None), "in done", "moved on since: where it stayed");
        assert_eq!(cancelled_foot("done"), "in done \u{b7} the rest not run");
    }
}

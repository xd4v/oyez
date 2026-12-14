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
        Outcome::Ok | Outcome::NotRun => {
            violet(&format!("\u{2713} {} \u{b7} {}", in_repo(title.to_string()), crate::date::clock(ran.duration)))
        }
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
        crate::hooks::plain(line)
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
    fn what_a_failure_left_is_said_then_a_retry_goes_on_under_it() {
        let left = ["push".to_string(), "install".to_string()];
        assert_eq!(shown(&not_run(&left)), "\u{258d} not run: push, install\n");
        assert_eq!(not_run(&[]), "", "the last step failed: nothing left");
        assert_eq!(shown(&retry("check")), "\n\u{258d} retry from check\n");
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

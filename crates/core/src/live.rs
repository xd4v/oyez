//! What works and what waits on you across every vault open, as ⌘Q's sheet and the menu bar say it
//! (`docs/plans/background-agents.md`, `oyez-quit`, `oyez-menu-bar`): each agent working or
//! waiting, each task whose hooks are running, in one order, and the words for them.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::agents::{Agents, Harness, Lit};
use crate::date;
use crate::space::PaneId;
use crate::task::TaskId;
use crate::words;

/// What a row is: an agent waiting on you (blue), one working (lime), a task's hooks running
/// (violet). In the order they are listed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Waiting,
    Working,
    Hooks,
}

/// One agent, or one task's hooks, and where to go for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub kind: Kind,
    pub vault: PathBuf,
    pub task: TaskId,
    /// The agent's pane; none for hooks.
    pub pane: Option<PaneId>,
    /// The agent as it calls itself (`Claude Code`, `pi`), or the column the hooks run for.
    pub who: String,
    /// What it is doing: `thinking`, `cargo test · 4m`, `needs permission`; the hook and for how
    /// long, `push 3s`.
    pub doing: String,
    /// Since when it has been doing it: the longest waiting is listed first.
    pub since: SystemTime,
}

/// Everything working and waiting, as it is now.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Live {
    rows: Vec<Row>,
}

/// How many of each.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub working: usize,
    pub waiting: usize,
    pub hooks: usize,
}

impl Live {
    /// A vault's agents that work or wait on you; one whose turn is over and seen is left out.
    pub fn add_agents(&mut self, vault: &Path, agents: &Agents, now: SystemTime) {
        for (task, pane, agent) in agents.each() {
            let kind = match agent.lit() {
                Some(Lit::Waiting) => Kind::Waiting,
                Some(Lit::Working) => Kind::Working,
                None => continue,
            };
            let who = match agent.harness.as_deref() {
                Some(name) => Harness::parse(name).map_or_else(|| words::shown(name), |known| known.title().into()),
                None => "an agent".into(),
            };
            let doing = match agents.agent_running(task, pane) {
                Some(running) if kind == Kind::Working => running.label(now),
                _ => agent.words().into(),
            };
            let row = Row {
                kind,
                vault: vault.to_path_buf(),
                task: task.clone(),
                pane: Some(pane),
                who,
                doing,
                since: agent.since,
            };
            self.rows.push(row);
        }
    }

    /// A task's hooks running for `column`: `hook` since `since`.
    pub fn add_hooks(
        &mut self,
        vault: &Path,
        task: TaskId,
        column: &str,
        hook: &str,
        since: SystemTime,
        now: SystemTime,
    ) {
        let elapsed = now.duration_since(since).unwrap_or_default();
        let doing = format!("{} {}", words::shown(hook), date::short(elapsed));
        let row = Row {
            kind: Kind::Hooks,
            vault: vault.to_path_buf(),
            task,
            pane: None,
            who: words::shown(column),
            doing,
            since,
        };
        self.rows.push(row);
    }

    /// Every row: what waits on you first, the longest waiting first; then what works, the
    /// longest working first; then hooks.
    pub fn rows(&self) -> Vec<&Row> {
        let mut rows: Vec<&Row> = self.rows.iter().collect();
        rows.sort_by_key(|row| (row.kind, row.since));
        rows
    }

    pub fn counts(&self) -> Counts {
        let count = |kind| self.rows.iter().filter(|row| row.kind == kind).count();
        Counts { working: count(Kind::Working), waiting: count(Kind::Waiting), hooks: count(Kind::Hooks) }
    }

    /// Whether ⌘Q asks first: something works that quitting would stop. Agents only waiting lose
    /// nothing; they come back waiting.
    pub fn asks_before_quitting(&self) -> bool {
        self.rows.iter().any(|row| row.kind != Kind::Waiting)
    }
}

impl Row {
    /// How ⌘Q's sheet says it: the agent, then its task and what it does (`Claude Code`,
    /// `drag-cards · thinking`); hooks, by their task (`export-md`, `moving to done · push 3s`).
    pub fn sheet_words(&self) -> (String, String) {
        match self.kind {
            Kind::Hooks => (self.task.to_string(), self.hooks_doing()),
            _ => (self.who.clone(), format!("{} \u{b7} {}", self.task, self.doing)),
        }
    }

    /// How the menu bar's menu says it: the task, then the agent and what it does
    /// (`drag-cards`, `Claude Code · thinking`); hooks, `moving to done · push 3s`.
    pub fn menu_words(&self) -> (String, String) {
        match self.kind {
            Kind::Hooks => (self.task.to_string(), self.hooks_doing()),
            _ => (self.task.to_string(), format!("{} \u{b7} {}", self.who, self.doing)),
        }
    }

    /// Hooks, as both say them: the column they run for, then the hook running.
    fn hooks_doing(&self) -> String {
        format!("moving to {} \u{b7} {}", self.who, self.doing)
    }
}

impl Counts {
    /// The line that matters: `3 agents working · 4 waiting on you · 1 hook running`, none said
    /// of what is none; `nothing running` with nothing.
    pub fn line(&self) -> String {
        let mut said = Vec::new();
        if self.working > 0 {
            said.push(format!("{} working", words::count(self.working, "agent")));
        }
        if self.waiting > 0 {
            said.push(format!("{} waiting on you", self.waiting));
        }
        if self.hooks > 0 {
            said.push(format!("{} running", words::count(self.hooks, "hook")));
        }
        if said.is_empty() { "nothing running".into() } else { said.join(" \u{b7} ") }
    }

    /// The menu bar item: a dot and a count for each kind there is, in the rows' order of working,
    /// waiting, hooks; none, an empty ring.
    pub fn shown(&self) -> Vec<(Kind, usize)> {
        [(Kind::Working, self.working), (Kind::Waiting, self.waiting), (Kind::Hooks, self.hooks)]
            .into_iter()
            .filter(|(_, count)| *count > 0)
            .collect()
    }

    /// ⌘Q's sentence: what works, and that quitting stops it (`3 agents are working and 1 hook is
    /// running, and quitting stops them.`), then the way to keep them working.
    pub fn quit_sentence(&self) -> String {
        let is = |count: usize, noun: &str, doing: &str| {
            let verb = if count == 1 { "is" } else { "are" };
            format!("{} {verb} {doing}", words::count(count, noun))
        };
        let mut what = Vec::new();
        if self.working > 0 {
            what.push(is(self.working, "agent", "working"));
        }
        if self.hooks > 0 {
            what.push(is(self.hooks, "hook", "running"));
        }
        let them = if self.working + self.hooks == 1 { "it" } else { "them" };
        format!(
            "{}, and quitting stops {them}. Keep them working instead: the window closes, and oyez stays in the menu bar until you open it again.",
            what.join(" and ")
        )
    }

    /// ⌘Q's line for what waits on you: `4 waiting`; none when none waits.
    pub fn waiting_words(&self) -> Option<String> {
        (self.waiting > 0).then(|| format!("{} waiting", self.waiting))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::{Detail, Report};
    use std::time::Duration;

    fn task(id: &str) -> TaskId {
        TaskId::parse(id).unwrap()
    }

    fn at(seconds: u64) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(seconds)
    }

    fn harness(name: &str) -> Detail {
        Detail { harness: Some(name.into()), ..Detail::default() }
    }

    /// Two vaults: in `/a`, Claude Code thinking since 10, pi needing you since 20, Codex done and
    /// seen; in `/b`, an unnamed agent done not seen since 5, and pi running `cargo test` since 30.
    fn live() -> Live {
        let mut a = Agents::default();
        a.report_with(&task("drag-cards"), PaneId(1), Report::Working, harness("claude"), at(10));
        a.report_with(&task("drag-cards"), PaneId(2), Report::NeedsYou, harness("pi"), at(20));
        a.report_with(&task("fix-auth"), PaneId(3), Report::Done, harness("codex"), at(1));
        a.look(&task("fix-auth"), &[PaneId(3)]);
        let mut b = Agents::default();
        b.report(&task("old"), PaneId(1), Report::Done, at(5));
        let running = Detail { command: Some("cargo test".into()), ..harness("pi") };
        b.report_with(&task("store"), PaneId(2), Report::Working, running, at(30));
        let mut live = Live::default();
        live.add_agents(Path::new("/a"), &a, at(270));
        live.add_agents(Path::new("/b"), &b, at(270));
        live.add_hooks(Path::new("/a"), task("export-md"), "done", "push", at(267), at(270));
        live
    }

    #[test]
    fn what_waits_on_you_comes_first_then_what_works_then_hooks() {
        let live = live();
        let order: Vec<(Kind, &str)> = live.rows().iter().map(|row| (row.kind, row.task.as_str())).collect();
        assert_eq!(
            order,
            [
                (Kind::Waiting, "old"),
                (Kind::Waiting, "drag-cards"),
                (Kind::Working, "drag-cards"),
                (Kind::Working, "store"),
                (Kind::Hooks, "export-md"),
            ],
            "the longest waiting, then the longest working, first; a turn seen is left out"
        );
        let first = live.rows()[0];
        assert_eq!((first.vault.as_path(), first.pane), (Path::new("/b"), Some(PaneId(1))), "where to go for it");
        assert_eq!(live.rows()[4].pane, None);
    }

    #[test]
    fn each_row_says_who_and_what_it_does() {
        let live = live();
        let sheet: Vec<(String, String)> = live.rows().iter().map(|row| row.sheet_words()).collect();
        assert_eq!(
            sheet,
            [
                ("an agent".into(), "old \u{b7} done".into()),
                ("pi".into(), "drag-cards \u{b7} needs you".into()),
                ("Claude Code".into(), "drag-cards \u{b7} thinking".into()),
                ("pi".into(), "store \u{b7} cargo test \u{b7} 4m".into()),
                ("export-md".into(), "moving to done \u{b7} push 3s".into()),
            ]
        );
        let menu: Vec<(String, String)> = live.rows().iter().map(|row| row.menu_words()).collect();
        assert_eq!(menu[2], ("drag-cards".into(), "Claude Code \u{b7} thinking".into()));
        assert_eq!(menu[4], ("export-md".into(), "moving to done \u{b7} push 3s".into()));
    }

    #[test]
    fn the_line_counts_what_there_is() {
        let counts = live().counts();
        assert_eq!(counts, Counts { working: 2, waiting: 2, hooks: 1 });
        assert_eq!(counts.line(), "2 agents working \u{b7} 2 waiting on you \u{b7} 1 hook running");
        let one = Counts { working: 1, waiting: 0, hooks: 2 };
        assert_eq!(one.line(), "1 agent working \u{b7} 2 hooks running");
        assert_eq!(Counts::default().line(), "nothing running");
    }

    #[test]
    fn the_item_shows_a_count_for_each_kind_there_is() {
        assert_eq!(live().counts().shown(), [(Kind::Working, 2), (Kind::Waiting, 2), (Kind::Hooks, 1)]);
        assert_eq!(Counts { working: 0, waiting: 3, hooks: 0 }.shown(), [(Kind::Waiting, 3)]);
        assert!(Counts::default().shown().is_empty(), "nothing: an empty ring");
    }

    #[test]
    fn quitting_asks_while_an_agent_works_or_a_hook_runs() {
        assert!(live().asks_before_quitting());
        let mut waiting = Agents::default();
        waiting.report(&task("a"), PaneId(1), Report::NeedsYou, at(1));
        let mut only_waiting = Live::default();
        only_waiting.add_agents(Path::new("/a"), &waiting, at(2));
        assert!(!only_waiting.asks_before_quitting(), "they come back waiting: nothing lost");
        let mut hooks = Live::default();
        hooks.add_hooks(Path::new("/a"), task("a"), "done", "push", at(1), at(2));
        assert!(hooks.asks_before_quitting());
        assert!(!Live::default().asks_before_quitting());
    }

    #[test]
    fn the_sheet_says_what_quitting_stops() {
        let keep =
            "Keep them working instead: the window closes, and oyez stays in the menu bar until you open it again.";
        let said = |working, hooks| Counts { working, waiting: 0, hooks }.quit_sentence();
        assert_eq!(said(3, 0), format!("3 agents are working, and quitting stops them. {keep}"));
        assert_eq!(said(1, 0), format!("1 agent is working, and quitting stops it. {keep}"));
        assert_eq!(said(2, 1), format!("2 agents are working and 1 hook is running, and quitting stops them. {keep}"));
        assert_eq!(said(0, 2), format!("2 hooks are running, and quitting stops them. {keep}"));
        assert_eq!(Counts { working: 1, waiting: 4, hooks: 0 }.waiting_words().as_deref(), Some("4 waiting"));
        assert_eq!(Counts { working: 1, waiting: 0, hooks: 0 }.waiting_words(), None);
    }
}

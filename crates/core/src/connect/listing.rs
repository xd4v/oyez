//! Settings › Agents as it lists them (decisions.md §6, `mockups/oyez-settings-agents.html`): each
//! agent once, its profiles under it, each switched on or off as the welcome ticks it; and the
//! words the page and the welcome share, so the two never drift.

use super::{Harness, Hooked, Profile};

/// What both ask, the welcome and the page.
pub const QUESTION: &str = "Which agents do you use?";

/// What connecting does, said once under the question, in short sentences (David, 13 December
/// 2026): a line each in the welcome.
pub const CONNECTED_MEANS: [&str; 2] =
    ["A connected agent shows everywhere when it is working or waiting on you.", "It can also manage its tasks."];

/// What turning one off does, on the page, where it can be.
pub const OFF_MEANS: &str = "Off puts its files back as they were.";

/// An agent with no profile on this Mac.
pub const NOT_FOUND: &str = "not found";

/// An agent as the page lists it: its profiles' rows, by their place in the page's rows; none,
/// it is not found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Agent {
    pub harness: Harness,
    pub rows: Vec<usize>,
}

/// Each agent once, in the agents' order, the rows of its profiles under it, as `harnesses` (each
/// row's agent) has them; an agent with none listed too, as not found (`connect::offered` gives a
/// profile to each one found).
pub fn agents(harnesses: impl IntoIterator<Item = Harness>) -> Vec<Agent> {
    let mut agents: Vec<Agent> = Harness::ALL.map(|harness| Agent { harness, rows: Vec::new() }).into();
    for (row, harness) in harnesses.into_iter().enumerate() {
        if let Some(agent) = agents.iter_mut().find(|agent| agent.harness == harness) {
            agent.rows.push(row);
        }
    }
    agents
}

/// A profile's name under its agent: `personal` for `~/.claude-personal`, `default` for its own.
pub fn name(profile: &Profile) -> String {
    profile.label().unwrap_or_else(|| "default".into())
}

/// What a profile's row shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    /// Its switch: on, connected.
    pub on: bool,
    /// Whether its switch takes a click: not while it changes, nor on without oyez to run.
    pub enabled: bool,
    /// Whether it offers its details: what connecting wrote.
    pub details: bool,
    /// What went wrong, said in coral under it.
    pub failed: Option<String>,
}

/// How a profile's row shows how it stands (`state`), what its last change said (`error`),
/// whether a change is under way (`busy`), and whether oyez is there to connect it to.
pub fn shown(state: &Result<Hooked, String>, error: Option<&str>, busy: bool, oyez_found: bool) -> Shown {
    let connected = matches!(state, Ok(Hooked::Yes | Hooked::Stale));
    // Out of date says nothing: oyez brings it up to date at launch (`connect::update`), or
    // another copy of oyez runs it, and it works.
    let failed = error.or(state.as_ref().err().map(String::as_str)).map(String::from);
    Shown {
        // Where it goes while it changes: a click flips it at once.
        on: connected != busy,
        enabled: !busy && (connected || oyez_found),
        details: connected,
        failed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn profile(harness: Harness, folder: &str) -> Profile {
        Profile { harness, folder: PathBuf::from(folder) }
    }

    #[test]
    fn each_agent_is_listed_once_its_profiles_under_it() {
        let profiles = [
            profile(Harness::Claude, "/Users/me/.claude"),
            profile(Harness::Claude, "/Users/me/.claude-clean"),
            profile(Harness::Claude, "/Users/me/.claude-personal"),
            profile(Harness::Pi, "/Users/me/.pi/agent"),
            profile(Harness::Pi, "/Users/me/.pi/agent-personal"),
        ];
        assert_eq!(
            agents(profiles.iter().map(|profile| profile.harness)),
            [
                Agent { harness: Harness::Claude, rows: vec![0, 1, 2] },
                Agent { harness: Harness::Pi, rows: vec![3, 4] },
                Agent { harness: Harness::Codex, rows: vec![] },
            ],
            "Codex, with no profile, listed as not found"
        );
        assert_eq!(agents([]).len(), 3, "none: each one, not found");
    }

    #[test]
    fn a_profile_is_named_under_its_agent() {
        assert_eq!(name(&profile(Harness::Claude, "/Users/me/.claude")), "default");
        assert_eq!(name(&profile(Harness::Claude, "/Users/me/.claude-personal")), "personal");
        assert_eq!(name(&profile(Harness::Pi, "/Users/me/.pi/agent-clean")), "clean");
    }

    #[test]
    fn its_switch_is_on_while_connected_and_shows_where_it_goes_while_it_changes() {
        let on = |state: Result<Hooked, String>, busy| shown(&state, None, busy, true).on;
        assert!(on(Ok(Hooked::Yes), false));
        assert!(on(Ok(Hooked::Stale), false), "out of date is still connected: off takes it out");
        assert!(!on(Ok(Hooked::No), false));
        assert!(!on(Err("unreadable".into()), false));
        assert!(on(Ok(Hooked::No), true), "turning on: on at once");
        assert!(!on(Ok(Hooked::Yes), true), "turning off: off at once");
    }

    #[test]
    fn its_switch_takes_a_click_unless_it_is_changing_or_would_write_hooks_that_run_nothing() {
        let enabled = |state: Hooked, busy, oyez| shown(&Ok(state), None, busy, oyez).enabled;
        assert!(enabled(Hooked::No, false, true));
        assert!(!enabled(Hooked::No, true, true), "changing");
        assert!(!enabled(Hooked::No, false, false), "no oyez to run: never connected");
        assert!(enabled(Hooked::Yes, false, false), "but always taken out");
    }

    #[test]
    fn a_connected_profile_offers_its_details_and_says_only_what_failed() {
        let yes = shown(&Ok(Hooked::Yes), None, false, true);
        assert_eq!(yes, Shown { on: true, enabled: true, details: true, failed: None }, "connected: nothing to say");
        assert!(!shown(&Ok(Hooked::No), None, false, true).details, "nothing written, nothing to detail");
        let stale = shown(&Ok(Hooked::Stale), None, false, true);
        assert_eq!(stale, yes, "out of date: oyez brings it up to date itself, or another oyez runs it");
        let failed = shown(&Ok(Hooked::Stale), Some("Claude Code was not found"), false, true);
        assert_eq!(failed.failed.as_deref(), Some("Claude Code was not found"));
        assert_eq!(shown(&Err("{ broken".into()), None, false, true).failed.as_deref(), Some("{ broken"));
    }

    #[test]
    fn what_connecting_does_is_said_in_short_sentences() {
        for sentence in CONNECTED_MEANS {
            assert!(sentence.ends_with('.') && sentence.matches(". ").count() == 0, "one sentence: {sentence}");
            assert!(sentence.chars().count() <= 76, "a line of the welcome's 80 columns: {sentence}");
        }
    }
}

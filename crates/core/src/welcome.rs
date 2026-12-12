//! The first task's welcome (`oyez welcome`, `docs/plans/agent-onboarding.md`): under the banner,
//! the agents on this Mac to connect, several at once, then the one to start on setting oyez up,
//! the prompt it starts with shown before it is sent (David, 12 December 2026). Its decisions
//! here; asking, connecting and starting are `oyez`'s.

use std::path::{Path, PathBuf};

use crate::agents::Harness;
use crate::connect::Profile;
use crate::setup::Ink;

/// An agent's profile as the welcome offers it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offer {
    pub profile: Profile,
    /// Its program, where your shell finds it; none, it cannot be started.
    pub program: Option<PathBuf>,
    pub version: Option<String>,
    pub connected: bool,
}

/// The prompt the agent chosen starts with: its task, and to follow its brief.
pub fn prompt(task_file: &Path) -> String {
    format!(
        "Set oyez up with me. Your task's file is {}: read its brief, ask me what it asks, and follow it.",
        task_file.display()
    )
}

/// What the person said to which agents to connect, `offers` numbered from 1: the numbers named
/// (`2 3`, `2,3`), all not yet connected (↵), or none (`n`). `Err` with how to say it.
pub fn to_connect(said: &str, offers: &[Offer]) -> Result<Vec<usize>, String> {
    let unconnected = |index: &usize| !offers[*index].connected;
    let said = said.trim();
    if said.is_empty() {
        return Ok((0..offers.len()).filter(unconnected).collect());
    }
    if matches!(said, "n" | "no" | "none") {
        return Ok(Vec::new());
    }
    let how = format!("say their numbers, 1 to {}: like 2 3; \u{21b5} for all, n for none", offers.len());
    let mut chosen = Vec::new();
    for word in said.split([' ', ',']).filter(|word| !word.is_empty()) {
        match word.parse::<usize>() {
            Ok(n) if (1..=offers.len()).contains(&n) => chosen.push(n - 1),
            _ => return Err(how),
        }
    }
    chosen.sort_unstable();
    chosen.dedup();
    Ok(chosen.into_iter().filter(unconnected).collect())
}

/// Which agent to start, of `count` numbered from 1: its index, or none (`n`). `Err` with how to
/// say it.
pub fn to_start(said: &str, count: usize) -> Result<Option<usize>, String> {
    match said.trim() {
        "" if count == 1 => Ok(Some(0)),
        "n" | "no" | "none" => Ok(None),
        said => match said.parse::<usize>() {
            Ok(n) if (1..=count).contains(&n) => Ok(Some(n - 1)),
            _ => Err(format!("say a number, 1 to {count}, or n to start one yourself")),
        },
    }
}

/// How an agent is started: its program, its arguments, and what is added to its environment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Launch {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
}

/// How `offer` is started on `prompt`, in its own profile: the variable that names a profile not
/// its agent's default (`CLAUDE_CONFIG_DIR`) set. None when its program is not found.
pub fn launch(offer: &Offer, prompt: &str) -> Option<Launch> {
    let program = offer.program.clone()?;
    let profile = &offer.profile;
    let folder = profile.folder.to_string_lossy().into_owned();
    let env = profile.label().map(|_| (profile.harness.profile_var().to_string(), folder));
    Some(Launch { program, args: vec![prompt.to_string()], env: env.into_iter().collect() })
}

/// The lines that offer `offers` to connect, and say the agents not found (`missing`), each
/// marked as oyez's (`ink`); `home` to say folders with `~`.
pub fn offered(offers: &[Offer], missing: &[Harness], home: Option<&Path>, ink: &Ink) -> Vec<String> {
    let Ink { automation, secondary, reset, .. } = ink;
    let bar = format!("{automation}\u{258d}{reset}");
    let folder = |offer: &Offer| crate::paths::tilde(&offer.profile.folder, home);
    let version = |offer: &Offer| match &offer.version {
        Some(version) => format!("{} \u{b7} {version}", offer.profile.harness.name()),
        None => offer.profile.harness.name().to_string(),
    };
    let titles = offers.iter().map(|offer| offer.profile.harness.title()).chain(missing.iter().map(|h| h.title()));
    let title_width = titles.map(|title| title.chars().count()).max().unwrap_or(0);
    let folder_width = offers.iter().map(|offer| folder(offer).chars().count()).max().unwrap_or(0);
    let version_width = offers.iter().map(|offer| version(offer).chars().count()).max().unwrap_or(0);
    let mut lines = vec![format!(
        "{bar} {secondary}Which agents do you use? Connected, an agent's dot follows it everywhere, and it gets oyez's tools.{reset}"
    )];
    for (n, offer) in offers.iter().enumerate() {
        let title = offer.profile.harness.title();
        let (folder, version) = (folder(offer), version(offer));
        let mut row = format!("{bar}   {}  {title:title_width$}  {secondary}{folder:folder_width$}  ", n + 1);
        if offer.connected {
            row.push_str(&format!("{version:version_width$}  connected{reset}"));
        } else {
            row.push_str(&format!("{version}{reset}"));
        }
        lines.push(row);
    }
    for harness in missing {
        lines.push(format!("{bar}      {secondary}{:title_width$}  not found on your PATH{reset}", harness.title()));
    }
    let unconnected: Vec<String> =
        offers.iter().enumerate().filter(|(_, offer)| !offer.connected).map(|(n, _)| (n + 1).to_string()).collect();
    let numbers = match unconnected.len() {
        1 => format!("its number ({})", unconnected[0]),
        _ => format!("their numbers ({})", unconnected.iter().take(2).cloned().collect::<Vec<_>>().join(" ")),
    };
    lines.push(format!("{bar} {secondary}connect: {numbers}, \u{21b5} all, n none{reset}"));
    lines
}

/// The lines that ask which of `startable` to start, showing the `prompt` it starts with, as it is
/// sent.
pub fn start_question(startable: &[&Offer], prompt: &str, home: Option<&Path>, ink: &Ink) -> Vec<String> {
    let Ink { automation, secondary, reset, .. } = ink;
    let bar = format!("{automation}\u{258d}{reset}");
    let title_width = startable.iter().map(|offer| offer.profile.harness.title().chars().count()).max().unwrap_or(0);
    let mut lines = vec![
        format!("{bar} {secondary}Which agent sets this vault up? It starts with this prompt:{reset}"),
        format!("{bar}   {prompt}"),
    ];
    for (n, offer) in startable.iter().enumerate() {
        let folder = crate::paths::tilde(&offer.profile.folder, home);
        let title = offer.profile.harness.title();
        lines.push(format!("{bar}   {}  {title:title_width$}  {secondary}{folder}{reset}", n + 1));
    }
    let numbers = match startable.len() {
        1 => "\u{21b5} or 1 \u{b7} n none, I'll start it myself".to_string(),
        count => {
            let named: Vec<String> = (1..=count).map(|n| n.to_string()).collect();
            let (last, rest) = named.split_last().expect("several");
            format!("{} or {last} \u{b7} n none, I'll start one myself", rest.join(", "))
        }
    };
    lines.push(format!("{bar} {secondary}{numbers}{reset}"));
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offer(harness: Harness, folder: &str, connected: bool) -> Offer {
        Offer {
            profile: Profile { harness, folder: PathBuf::from(folder) },
            program: Some(PathBuf::from(format!("/opt/bin/{}", harness.name()))),
            version: Some(match harness {
                Harness::Pi => "0.84.2".into(),
                _ => "2.1.4".into(),
            }),
            connected,
        }
    }

    fn offers() -> Vec<Offer> {
        vec![
            offer(Harness::Claude, "/Users/me/.claude", true),
            offer(Harness::Claude, "/Users/me/.claude-personal", false),
            offer(Harness::Pi, "/Users/me/.pi/agent", false),
        ]
    }

    #[test]
    fn it_lists_each_profile_with_its_folder_and_version_and_says_what_is_missing() {
        let lines = offered(&offers(), &[Harness::Codex], Some(Path::new("/Users/me")), &Ink::plain());
        assert_eq!(
            lines,
            [
                "\u{258d} Which agents do you use? Connected, an agent's dot follows it everywhere, and it gets oyez's tools.",
                "\u{258d}   1  Claude Code  ~/.claude           claude \u{b7} 2.1.4  connected",
                "\u{258d}   2  Claude Code  ~/.claude-personal  claude \u{b7} 2.1.4",
                "\u{258d}   3  pi           ~/.pi/agent         pi \u{b7} 0.84.2",
                "\u{258d}      Codex        not found on your PATH",
                "\u{258d} connect: their numbers (2 3), \u{21b5} all, n none",
            ]
        );
    }

    #[test]
    fn its_hint_names_the_numbers_of_those_not_connected() {
        let mut offers = offers();
        offers[1].connected = true;
        let lines = offered(&offers, &[], None, &Ink::plain());
        assert_eq!(lines.last().unwrap(), "\u{258d} connect: its number (3), \u{21b5} all, n none");
        offers.push(offer(Harness::Codex, "/Users/me/.codex", false));
        let lines = offered(&offers, &[], None, &Ink::plain());
        assert_eq!(lines.last().unwrap(), "\u{258d} connect: their numbers (3 4), \u{21b5} all, n none");
    }

    #[test]
    fn several_are_connected_at_once_or_all_or_none() {
        let offers = offers();
        assert_eq!(to_connect("2 3", &offers), Ok(vec![1, 2]));
        assert_eq!(to_connect(" 3,2 ", &offers), Ok(vec![1, 2]), "in their order, once each");
        assert_eq!(to_connect("", &offers), Ok(vec![1, 2]), "all those not connected yet");
        assert_eq!(to_connect("n", &offers), Ok(vec![]));
        assert_eq!(to_connect("1", &offers), Ok(vec![]), "connected already: nothing to do");
        assert!(to_connect("4", &offers).unwrap_err().contains("1 to 3"), "a number not offered");
        assert!(to_connect("pi", &offers).is_err(), "said as numbers");
    }

    #[test]
    fn it_asks_which_to_start_showing_the_prompt_as_it_is_sent() {
        let offers = offers();
        let startable: Vec<&Offer> = vec![&offers[0], &offers[2]];
        let lines = start_question(&startable, "Set oyez up with me.", Some(Path::new("/Users/me")), &Ink::plain());
        assert_eq!(
            lines,
            [
                "\u{258d} Which agent sets this vault up? It starts with this prompt:",
                "\u{258d}   Set oyez up with me.",
                "\u{258d}   1  Claude Code  ~/.claude",
                "\u{258d}   2  pi           ~/.pi/agent",
                "\u{258d} 1 or 2 \u{b7} n none, I'll start one myself",
            ]
        );
        let one = start_question(&startable[..1], "go", None, &Ink::plain());
        assert_eq!(one.last().unwrap(), "\u{258d} \u{21b5} or 1 \u{b7} n none, I'll start it myself");
    }

    #[test]
    fn one_is_started_or_none() {
        assert_eq!(to_start("2", 3), Ok(Some(1)));
        assert_eq!(to_start("n", 3), Ok(None));
        assert_eq!(to_start("", 1), Ok(Some(0)), "\u{21b5} with one to start: that one");
        assert!(to_start("", 2).is_err(), "with several, a number");
        assert!(to_start("4", 3).is_err());
    }

    #[test]
    fn the_prompt_names_its_task_and_asks_it_to_follow_the_brief() {
        let said = prompt(Path::new("/Users/me/oyez/boards/tasks/set-up-oyez.md"));
        assert_eq!(
            said,
            "Set oyez up with me. Your task's file is /Users/me/oyez/boards/tasks/set-up-oyez.md: \
             read its brief, ask me what it asks, and follow it."
        );
    }

    #[test]
    fn an_agent_starts_on_its_prompt_in_its_own_profile() {
        let offers = offers();
        let go = vec!["go".to_string()];
        let launched = launch(&offers[0], "go").unwrap();
        assert_eq!(launched, Launch { program: "/opt/bin/claude".into(), args: go.clone(), env: vec![] });
        let personal = launch(&offers[1], "go").unwrap();
        assert_eq!(personal.env, [("CLAUDE_CONFIG_DIR".to_string(), "/Users/me/.claude-personal".to_string())]);
        assert_eq!(launch(&offers[2], "go").unwrap(), Launch { program: "/opt/bin/pi".into(), args: go, env: vec![] });
        let not_found = Offer { program: None, ..offers[2].clone() };
        assert_eq!(launch(&not_found, "go"), None, "nothing to start");
    }
}

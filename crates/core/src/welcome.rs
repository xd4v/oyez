//! The first task's welcome (`oyez welcome`, `docs/plans/agent-onboarding.md`): under the banner,
//! a menu of the agents on this Mac to connect, several at once, then one of the one to start on
//! setting oyez up, the prompt it starts with shown before it is sent (David, 12 December 2026:
//! "a multiselect menu"). Its decisions here, keys to lines; the terminal, connecting and starting
//! are `oyez`'s.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::agents::Harness;
use crate::connect::{Profile, listing};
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
        "Help me setup oyez. See {}: read the brief, ask me what the brief asks, and follow it.",
        task_file.display()
    )
}

/// What the welcome opens with: a line of room, the banner (`header`, as `banner::header` gives
/// it), then how to have the welcome again, room before and after it, the first question below.
pub fn opening(header: &[String], ink: &Ink) -> Vec<String> {
    let mut lines = vec![String::new()];
    if !header.is_empty() {
        // Its own blank line last is the room before the sentence.
        lines.extend(header.iter().cloned());
        if header.last().is_some_and(|line| !line.is_empty()) {
            lines.push(String::new());
        }
    }
    lines.extend([rerun(ink), String::new()]);
    lines
}

/// How to have the welcome again.
fn rerun(ink: &Ink) -> String {
    let Ink { automation, secondary, reset, .. } = ink;
    format!(
        "{automation}\u{258d}{reset} {secondary}You can re-run this setup using{reset} oyez welcome{secondary}.{reset}"
    )
}

/// What a question in the terminal is, to be asked in place: its lines (its question first, drawn
/// once), and what bytes typed make of it.
pub trait Asked {
    type Answer;
    /// Its lines, each marked as oyez's (`ink`); `ended`, as it stays once answered.
    fn lines(&self, ink: &Ink, ended: bool) -> Vec<String>;
    /// How many of its lines are its question, drawn once above the rest.
    fn question_len(&self) -> usize;
    /// Takes what was typed: its answer, once it has one.
    fn take(&mut self, bytes: &[u8]) -> Option<Self::Answer>;
}

/// What a key typed into a field is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Typed {
    Char(char),
    /// Backspace, as either byte a terminal sends for it.
    Back,
    /// Ctrl-U: all of it.
    Clear,
    Enter,
    /// Escape, or Ctrl-C.
    Cancel,
}

/// What was typed in `bytes`, for a field: printable characters, and its keys; arrows and the rest
/// ignored.
pub fn typed(bytes: &[u8]) -> Vec<Typed> {
    let mut typed = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let key = match bytes[at] {
            0x1b => match bytes.get(at + 1) {
                // An escape sequence (an arrow): its letter ends it.
                Some(b'[' | b'O') => {
                    at += 2;
                    while at < bytes.len() && !bytes[at].is_ascii_alphabetic() && bytes[at] != b'~' {
                        at += 1;
                    }
                    None
                }
                _ => Some(Typed::Cancel),
            },
            0x03 => Some(Typed::Cancel),
            0x7f | 0x08 => Some(Typed::Back),
            0x15 => Some(Typed::Clear),
            b'\r' | b'\n' => Some(Typed::Enter),
            byte @ 0x20..=0x7e => Some(Typed::Char(byte as char)),
            _ => None,
        };
        typed.extend(key);
        at += 1;
    }
    typed
}

/// How a field ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answered {
    /// A username, or none (nothing typed).
    Username(Option<String>),
    Cancelled,
}

/// A field in a terminal: your username, as GitHub or GitLab has it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    value: String,
    /// Why what was typed is not one, said under it.
    wrong: Option<String>,
}

impl Field {
    /// Asking your username, `known` already in it (what is set, else what ssh greeted you by).
    pub fn username(known: Option<&str>) -> Field {
        Field { value: known.unwrap_or_default().to_string(), wrong: None }
    }

    /// Its question, each line in the quiet tone (`true`) or not; an empty one a line of room.
    fn question() -> [(&'static str, bool); 3] {
        [("What's your GitHub or GitLab username?", false), ("Tasks you start are assigned to it.", true), ("", true)]
    }
}

impl Asked for Field {
    type Answer = Answered;

    fn lines(&self, ink: &Ink, ended: bool) -> Vec<String> {
        let Ink { automation, you, secondary, failed, reset, .. } = ink;
        let bar = format!("{automation}\u{258d}{reset}");
        let mut lines: Vec<String> = Field::question()
            .iter()
            .map(|(text, quiet)| match (text.is_empty(), quiet) {
                (true, _) => bar.clone(),
                (false, true) => format!("{bar} {secondary}{text}{reset}"),
                (false, false) => format!("{bar} {text}"),
            })
            .collect();
        match ended {
            true => lines.push(format!("{bar}   {}", self.value)),
            false => lines.push(format!("{bar} {you}\u{203a}{reset} {}{you}\u{258f}{reset}", self.value)),
        }
        if !ended {
            lines.extend(self.wrong.as_ref().map(|why| format!("{bar} {failed}{why}{reset}")));
            lines.push(format!("{bar} {secondary}\u{21b5} submit \u{b7} esc exit{reset}"));
        }
        lines
    }

    fn question_len(&self) -> usize {
        Field::question().len()
    }

    fn take(&mut self, bytes: &[u8]) -> Option<Answered> {
        for key in typed(bytes) {
            match key {
                Typed::Char(c) => self.value.push(c),
                Typed::Back => {
                    self.value.pop();
                }
                Typed::Clear => self.value.clear(),
                Typed::Cancel => return Some(Answered::Cancelled),
                Typed::Enter => match crate::you::username(&self.value) {
                    Ok(name) => return Some(Answered::Username(name)),
                    Err(why) => {
                        self.wrong = Some(why);
                        continue;
                    }
                },
            }
            self.wrong = None;
        }
        None
    }
}

impl Asked for Menu {
    type Answer = Outcome;

    fn lines(&self, ink: &Ink, ended: bool) -> Vec<String> {
        Menu::lines(self, ink, ended)
    }

    fn question_len(&self) -> usize {
        Menu::question_len(self)
    }

    fn take(&mut self, bytes: &[u8]) -> Option<Outcome> {
        keys(bytes).into_iter().find_map(|key| self.press(key))
    }
}

/// A key, as the menus take them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    /// Space: tick or untick.
    Toggle,
    Enter,
    /// Escape, or Ctrl-C.
    Cancel,
}

/// The keys in `bytes`, as a terminal with no line editing sends them: arrows in either of their
/// forms (`ESC [ A`, `ESC O A`), `k` and `j` too; an Escape alone is Cancel. The rest is ignored.
pub fn keys(bytes: &[u8]) -> Vec<Key> {
    let mut keys = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let key = match bytes[at] {
            0x1b => match (bytes.get(at + 1), bytes.get(at + 2)) {
                (Some(b'[' | b'O'), Some(last)) => {
                    at += 2;
                    match last {
                        b'A' => Some(Key::Up),
                        b'B' => Some(Key::Down),
                        _ => None,
                    }
                }
                _ => Some(Key::Cancel),
            },
            0x03 => Some(Key::Cancel),
            b' ' => Some(Key::Toggle),
            b'\r' | b'\n' => Some(Key::Enter),
            b'k' => Some(Key::Up),
            b'j' => Some(Key::Down),
            _ => None,
        };
        keys.extend(key);
        at += 1;
    }
    keys
}

/// How a menu ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The rows chosen, by their index in what it was made from: ticked in a menu of several,
    /// the one under the cursor in a menu of one.
    Chosen(Vec<usize>),
    Cancelled,
}

/// A row of a menu: its words, and whether it can be chosen. One that cannot is ticked already
/// (an agent connected) or left out (one not found).
#[derive(Clone, Debug, PartialEq, Eq)]
struct Row {
    /// Its name, then what is said of it in the quiet tone.
    name: String,
    said: String,
    ticked: bool,
    choosable: bool,
}

/// A menu in a terminal: its question, its rows, where its cursor is and what is ticked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Menu {
    /// Its question's lines, each in the quiet tone (`true`) or not.
    question: Vec<(String, bool)>,
    rows: Vec<Row>,
    /// Several can be ticked (connecting), or one is chosen (starting).
    several: bool,
    cursor: usize,
    ticked: BTreeSet<usize>,
    hint: &'static str,
}

impl Menu {
    /// The agents to connect: each offer a row, those connected ticked already, those not found
    /// (`missing`) said; `home` to say folders with `~`.
    pub fn connect(offers: &[Offer], missing: &[Harness], home: Option<&Path>) -> Menu {
        let folder = |offer: &Offer| crate::paths::tilde(&offer.profile.folder, home);
        let version = |offer: &Offer| match &offer.version {
            Some(version) => format!("{} \u{b7} {version}", offer.profile.harness.name()),
            None => offer.profile.harness.name().to_string(),
        };
        let titles = offers.iter().map(|offer| offer.profile.harness.title()).chain(missing.iter().map(|h| h.title()));
        let title_width = titles.map(|title| title.chars().count()).max().unwrap_or(0);
        let folder_width = offers.iter().map(|offer| folder(offer).chars().count()).max().unwrap_or(0);
        let version_width = offers.iter().map(|offer| version(offer).chars().count()).max().unwrap_or(0);
        let mut rows: Vec<Row> = offers
            .iter()
            .map(|offer| {
                let said = match offer.connected {
                    true => format!("{:folder_width$}  {:version_width$}  connected", folder(offer), version(offer)),
                    false => format!("{:folder_width$}  {}", folder(offer), version(offer)),
                };
                let name = format!("{:title_width$}", offer.profile.harness.title());
                Row { name, said, ticked: offer.connected, choosable: !offer.connected }
            })
            .collect();
        rows.extend(missing.iter().map(|harness| Row {
            name: String::new(),
            said: format!("{:title_width$}  {} on your PATH", harness.title(), listing::NOT_FOUND),
            ticked: false,
            choosable: false,
        }));
        // Asked as Settings › Agents asks it, in its words.
        let mut question = vec![(listing::QUESTION.to_string(), false)];
        question.extend(listing::CONNECTED_MEANS.map(|sentence| (sentence.to_string(), true)));
        // A line between the question and the list.
        question.push((String::new(), true));
        Menu::of(question, rows, true, "\u{2191}\u{2193} move \u{b7} space tick \u{b7} \u{21b5} submit \u{b7} esc exit")
    }

    /// The agent to start, of `startable`, showing the `prompt` it starts with.
    pub fn start(startable: &[&Offer], prompt: &str, home: Option<&Path>) -> Menu {
        let title_width =
            startable.iter().map(|offer| offer.profile.harness.title().chars().count()).max().unwrap_or(0);
        let rows = startable
            .iter()
            .map(|offer| Row {
                name: format!("{:title_width$}", offer.profile.harness.title()),
                said: crate::paths::tilde(&offer.profile.folder, home),
                ticked: false,
                choosable: true,
            })
            .collect();
        let question = vec![
            ("What agent do you want to use to set up oyez? We'll send it this prompt:".to_string(), true),
            (format!("  {prompt}"), false),
            (String::new(), true),
        ];
        Menu::of(question, rows, false, "\u{2191}\u{2193} move \u{b7} \u{21b5} submit \u{b7} esc exit")
    }

    fn of(question: Vec<(String, bool)>, rows: Vec<Row>, several: bool, hint: &'static str) -> Menu {
        let cursor = rows.iter().position(|row| row.choosable).unwrap_or(0);
        Menu { question, rows, several, cursor, ticked: BTreeSet::new(), hint }
    }

    /// How many of its lines are its question, drawn once above its rows.
    pub fn question_len(&self) -> usize {
        self.question.len()
    }

    /// Whether a row can be chosen: else it is not asked.
    pub fn asks(&self) -> bool {
        self.rows.iter().any(|row| row.choosable)
    }

    /// Takes `key`: how the menu ended, if it did.
    pub fn press(&mut self, key: Key) -> Option<Outcome> {
        let choosable = |index: &usize| self.rows[*index].choosable;
        match key {
            Key::Up => self.cursor = (0..self.cursor).rev().find(choosable).unwrap_or(self.cursor),
            Key::Down => self.cursor = (self.cursor + 1..self.rows.len()).find(choosable).unwrap_or(self.cursor),
            Key::Toggle if self.several && self.rows.get(self.cursor).is_some_and(|row| row.choosable) => {
                if !self.ticked.remove(&self.cursor) {
                    self.ticked.insert(self.cursor);
                }
            }
            Key::Toggle => {}
            Key::Enter if self.several => return Some(Outcome::Chosen(self.ticked.iter().copied().collect())),
            Key::Enter => return self.asks().then(|| Outcome::Chosen(vec![self.cursor])),
            Key::Cancel => return Some(Outcome::Cancelled),
        }
        None
    }

    /// Its lines, each marked as oyez's (`ink`); `ended`, without its cursor and keys.
    pub fn lines(&self, ink: &Ink, ended: bool) -> Vec<String> {
        let Ink { automation, you, secondary, reset, .. } = ink;
        let bar = format!("{automation}\u{258d}{reset}");
        let mut lines: Vec<String> = self
            .question
            .iter()
            .map(|(text, quiet)| match (text.is_empty(), quiet) {
                (true, _) => bar.clone(),
                (false, true) => format!("{bar} {secondary}{text}{reset}"),
                (false, false) => format!("{bar} {text}"),
            })
            .collect();
        for (index, row) in self.rows.iter().enumerate() {
            let cursor = match !ended && index == self.cursor && row.choosable {
                true => format!("{you}\u{203a}{reset}"),
                false => " ".to_string(),
            };
            let tick = match (self.several, row.choosable || row.ticked) {
                (false, _) => String::new(),
                (true, false) => "    ".to_string(),
                (true, true) if row.ticked || self.ticked.contains(&index) => "[x] ".to_string(),
                (true, true) => "[ ] ".to_string(),
            };
            let line = match (row.choosable, row.name.is_empty()) {
                (_, true) => format!("{bar} {cursor} {tick}{secondary}{}{reset}", row.said),
                (true, false) => format!("{bar} {cursor} {tick}{}  {secondary}{}{reset}", row.name, row.said),
                (false, false) => format!("{bar} {cursor} {secondary}{tick}{}  {}{reset}", row.name, row.said),
            };
            lines.push(line);
        }
        if !ended {
            lines.push(format!("{bar} {secondary}{}{reset}", self.hint));
        }
        lines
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

    fn home() -> Option<&'static Path> {
        Some(Path::new("/Users/me"))
    }

    #[test]
    fn it_opens_with_room_around_the_banner_and_how_to_run_it_again() {
        // The banner as `banner::header` gives it, its close and a blank line last.
        let header = ["BOX".to_string(), "HEADLINE".to_string(), "CLOSE".to_string(), String::new()];
        assert_eq!(
            opening(&header, &Ink::plain()),
            ["", "BOX", "HEADLINE", "CLOSE", "", "\u{258d} You can re-run this setup using oyez welcome.", "",],
            "a line before the banner, and before and after the sentence (David, 12 December 2026)"
        );
        assert_eq!(opening(&[], &Ink::plain()).len(), 3, "no banner (not a terminal): the sentence, room around it");
    }

    #[test]
    fn typing_is_read_as_a_terminal_sends_it() {
        use Typed::*;
        assert_eq!(typed(b"xd4v"), [Char('x'), Char('d'), Char('4'), Char('v')]);
        assert_eq!(typed(b"\x7f\x08\x15"), [Back, Back, Clear], "Backspace either way, Ctrl-U");
        assert_eq!(typed(b"\r\x1b\x03"), [Enter, Cancel, Cancel]);
        assert_eq!(typed(b"\x1b[D\x1b[A"), [], "arrows: nothing");
    }

    #[test]
    fn the_username_field_starts_with_what_is_known_and_says_a_name_that_is_none() {
        let mut field = Field::username(Some("xd4v"));
        assert_eq!(
            field.lines(&Ink::plain(), false),
            [
                "\u{258d} What's your GitHub or GitLab username?",
                "\u{258d} Tasks you start are assigned to it.",
                "\u{258d}",
                "\u{258d} \u{203a} xd4v\u{258f}",
                "\u{258d} \u{21b5} submit \u{b7} esc exit",
            ]
        );
        assert_eq!(field.take(b"\r"), Some(Answered::Username(Some("xd4v".into()))), "\u{21b5}: what it holds");
        let mut field = Field::username(None);
        assert_eq!(field.take(b"Jane Doe"), None);
        assert_eq!(field.take(b"\r"), None, "not a username: it stays");
        let lines = field.lines(&Ink::plain(), false);
        assert!(lines.iter().any(|line| line.contains("is not a username")), "said: {lines:?}");
        assert_eq!(field.take(b"\x15jane\x7fe"), None);
        assert_eq!(field.take(b"\r"), Some(Answered::Username(Some("jane".into()))), "cleared, typed, one taken back");
        assert_eq!(Field::username(None).take(b"\r"), Some(Answered::Username(None)), "none typed: none");
        assert_eq!(Field::username(Some("x")).take(b"\x1b"), Some(Answered::Cancelled));
        let ended = Field::username(Some("xd4v")).lines(&Ink::plain(), true);
        assert_eq!(ended.last().unwrap(), "\u{258d}   xd4v", "answered: no caret, no keys");
    }

    #[test]
    fn keys_are_read_as_a_terminal_sends_them() {
        use Key::*;
        assert_eq!(keys(b"\x1b[A\x1b[B\x1bOA\x1bOB"), [Up, Down, Up, Down], "arrows, either form");
        assert_eq!(keys(b"kj"), [Up, Down]);
        assert_eq!(keys(b" \r\n"), [Toggle, Enter, Enter]);
        assert_eq!(keys(b"\x1b"), [Cancel], "an Escape alone");
        assert_eq!(keys(b"\x03"), [Cancel], "Ctrl-C");
        assert_eq!(keys(b"x\x7f\x1b[C"), [], "the rest ignored: no ^? printed, nothing done");
    }

    #[test]
    fn the_agents_menu_ticks_several_and_connects_them() {
        let mut menu = Menu::connect(&offers(), &[Harness::Codex], home());
        assert!(menu.asks());
        assert_eq!(
            menu.lines(&Ink::plain(), false),
            [
                "\u{258d} Which agents do you use?",
                "\u{258d} A connected agent shows everywhere when it is working or waiting on you.",
                "\u{258d} It can also manage its tasks.",
                "\u{258d}",
                "\u{258d}   [x] Claude Code  ~/.claude           claude \u{b7} 2.1.4  connected",
                "\u{258d} \u{203a} [ ] Claude Code  ~/.claude-personal  claude \u{b7} 2.1.4",
                "\u{258d}   [ ] pi           ~/.pi/agent         pi \u{b7} 0.84.2",
                "\u{258d}       Codex        not found on your PATH",
                "\u{258d} \u{2191}\u{2193} move \u{b7} space tick \u{b7} \u{21b5} submit \u{b7} esc exit",
            ],
            "the cursor on the first not connected"
        );
        assert_eq!(menu.press(Key::Toggle), None);
        assert_eq!(menu.press(Key::Down), None);
        assert_eq!(menu.press(Key::Toggle), None);
        assert_eq!(menu.press(Key::Down), None, "the last it can be on: it stays");
        assert_eq!(menu.press(Key::Up), None);
        assert_eq!(menu.press(Key::Up), None, "never on one connected: it stays");
        assert!(menu.lines(&Ink::plain(), false)[5].starts_with("\u{258d} \u{203a} [x] Claude Code"));
        assert_eq!(menu.press(Key::Enter), Some(Outcome::Chosen(vec![1, 2])));
        let ended = menu.lines(&Ink::plain(), true);
        assert!(ended.iter().all(|line| !line.contains('\u{203a}') && !line.contains("move")), "{ended:?}");
    }

    #[test]
    fn untick_or_leave_it() {
        let mut menu = Menu::connect(&offers(), &[], home());
        menu.press(Key::Toggle);
        menu.press(Key::Toggle);
        assert_eq!(menu.press(Key::Enter), Some(Outcome::Chosen(vec![])), "none ticked: none connected");
        assert_eq!(Menu::connect(&offers(), &[], home()).press(Key::Cancel), Some(Outcome::Cancelled));
        let all_connected = [offer(Harness::Claude, "/Users/me/.claude", true)];
        assert!(!Menu::connect(&all_connected, &[], home()).asks(), "nothing to ask");
    }

    #[test]
    fn the_start_menu_shows_the_prompt_and_starts_the_one_chosen() {
        let offers = offers();
        let mut menu = Menu::start(&[&offers[0], &offers[2]], "Set oyez up.", home());
        assert_eq!(
            menu.lines(&Ink::plain(), false),
            [
                "\u{258d} What agent do you want to use to set up oyez? We'll send it this prompt:",
                "\u{258d}   Set oyez up.",
                "\u{258d}",
                "\u{258d} \u{203a} Claude Code  ~/.claude",
                "\u{258d}   pi           ~/.pi/agent",
                "\u{258d} \u{2191}\u{2193} move \u{b7} \u{21b5} submit \u{b7} esc exit",
            ]
        );
        assert_eq!(menu.press(Key::Toggle), None, "one is chosen: no ticks");
        menu.press(Key::Down);
        assert_eq!(menu.press(Key::Enter), Some(Outcome::Chosen(vec![1])));
        assert_eq!(Menu::start(&[&offers[0]], "go", home()).press(Key::Cancel), Some(Outcome::Cancelled));
    }

    #[test]
    fn the_prompt_names_its_task_and_asks_it_to_follow_the_brief() {
        let said = prompt(Path::new("/Users/me/oyez/boards/tasks/set-up-oyez.md"));
        assert_eq!(
            said,
            "Help me setup oyez. See /Users/me/oyez/boards/tasks/set-up-oyez.md: read the brief, ask me \
             what the brief asks, and follow it."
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

//! The live tools (decisions.md §10, `docs/plans/live-tools.md`): an agent runs commands in panes
//! you can see, and reads them, through the running app's socket. Each is one request; the app
//! answers with a pane or in words, and the agent hears them as they are.

use std::path::PathBuf;
use std::time::Duration;

use oyez_core::callers::{Secret, outside};
use oyez_core::json::Json;
use oyez_core::protocol::{PaneRef, Reply, Request, Sent};
use oyez_core::runs::{MAX_READ_LINES, MAX_WAIT};
use oyez_core::say;
use oyez_core::socket::{self, ClientError};
use oyez_core::space::PaneId;
use oyez_core::task::TaskId;

use crate::tools::{CREATE_TASK, TASK, Tool, arg};

/// The running app, and the agent's pane in it.
pub struct App {
    pub socket: PathBuf,
    pub pane: Option<PaneId>,
    /// The pane's secret (`OYEZ_SECRET`), which proves the agent runs in it.
    pub secret: Option<Secret>,
    /// The vault the server serves, named in every request.
    pub vault: PathBuf,
}

impl App {
    /// Asks the app, naming the vault, with the pane's secret.
    fn call(&self, request: Request, wait: Duration) -> Result<oyez_core::protocol::Response, ClientError> {
        socket::call(&self.socket, &Sent { vault: Some(self.vault.clone()), secret: self.secret, request }, wait)
    }
}

/// Said when a caller naming a pane, without its secret, is refused as from outside oyez: an agent
/// whose connection predates the secret (Codex passes only what its config names), or a script
/// that set `OYEZ_PANE`. Which, oyez cannot tell, so the way out is said for the agent, if it is one.
fn not_passed() -> String {
    say!(
        "refused: oyez cannot tell this agent is in one of its panes. If it is, reconnect it in Settings \u{203a} Agents, \
         then start it again"
    )
}

/// Tells the running app the agent wrote `path` of the vault at `root`, so its commit is the
/// agent's (decisions.md §12). Without the app, or without its task, pane or secret (the app then
/// refuses it), nothing is said: the edit is committed all the same, as yours.
pub fn wrote(app: Option<&App>, here: Option<&str>, root: &std::path::Path, path: &std::path::Path) {
    let (Some(app), Some(task)) = (app, here.and_then(|here| TaskId::parse(here).ok())) else { return };
    let (Some(pane), Ok(path)) = (app.pane, path.strip_prefix(root)) else { return };
    let request = Request::Wrote { task, pane, path: path.to_string_lossy().into_owned() };
    let _ = app.call(request, ANSWER_WAIT);
}

/// Said when a live tool is called from outside an oyez pane: it has no task of its own.
fn not_in_pane() -> String {
    say!("the live tools work from an oyez pane: run the agent in a task's pane")
}

/// How long a request waits for the app beyond what it asks to wait for: its UI answers within 5 s.
const ANSWER_WAIT: Duration = Duration::from_secs(10);

/// The tools that open panes and run in them: not offered when agents do not open panes here
/// (Settings › Agents).
pub(crate) const PANES: [&str; 4] = ["run", "open_pane", "wait_for_exit", "create_and_start_task"];

/// A pane's name, as the person sees it in its tab (as ⌘R names it).
const NAME: (&str, &str, &str, bool) = (
    "name",
    "string",
    "What the person sees it called, in its tab: what it is for (`Snyk token`, `dev server`), so you both say that, not its number.",
    false,
);

pub(crate) const TOOLS: [Tool; 8] = [
    Tool {
        name: "run",
        description: "Runs a shell command in a pane the person can see, next to yours: use it for anything \
                      that may take more than a few seconds (builds, tests, servers). Answers at once with \
                      its pane; then wait_for_exit. A new pane shows once it has run 10 seconds, so a quick \
                      command never flashes one; show_now shows it at once, for something the person types \
                      into (a token, a prompt).",
        takes: &[
            ("command", "string", "The command, as typed at a prompt (your login shell, your folder).", true),
            ("pane", "string", "Type it into this pane instead of a new one: its handle (`fabu`).", false),
            NAME,
            ("show_now", "boolean", "Show its pane at once: the person types into it (a token, a prompt).", false),
        ],
    },
    Tool {
        name: "wait_for_exit",
        description: "Waits for what runs in a pane to end, a minute at most: how it ended (ok, failed and \
                      its exit code, or stopped by the user), or that it still runs, with its last line. \
                      Your turn comes back to you meanwhile: answer the person, then wait again.",
        takes: &[
            ("pane", "string", "The pane, by its handle as run or open_pane said (`fabu`).", true),
            ("seconds", "integer", "How long to wait, at most 60 (the default).", false),
        ],
    },
    Tool {
        name: "read_pane",
        description: "What a terminal of your task shows, its scrollback included: when the person says to \
                      check the terminal, the server or the logs. Without a pane, the other one of your \
                      task's panes, or, when there are several, which there are and what runs in each.",
        takes: &[
            (
                "pane",
                "string",
                "The pane, by its handle (`fabu`, or `task-id/fabu` as copied); none for the other one.",
                false,
            ),
            ("lines", "integer", "How many, at most 1000 (100 by default).", false),
        ],
    },
    Tool {
        name: "open_pane",
        description: "Opens a shell pane next to yours, without taking the person's keyboard: beside yours \
                      when it is the only one, else a tab of the pane next to it.",
        takes: &[
            ("direction", "string", "right (the default) or down, when yours is the only pane.", false),
            ("cwd", "string", "Its folder; yours by default.", false),
            NAME,
        ],
    },
    Tool {
        name: "close_pane",
        description: "Closes a pane, stopping what runs in it. Never your own.",
        takes: &[("pane", "string", "The pane, by its handle (`fabu`).", true)],
    },
    Tool {
        name: "open_space",
        description: "Starts a task's space in oyez if it is not running, without changing what the person \
                      looks at, and lists its panes and what runs in each.",
        takes: &[TASK],
    },
    Tool {
        name: "create_and_start_task",
        description: "Creates a task as create_task does, then starts an agent like you in it (the same agent, in \
                      the same profile), in its first pane, behind the window, once its copies are set up: it is \
                      told `start` and reads its task. Use it only when the person asks for the task to be \
                      started; else create_task.",
        takes: CREATE_TASK,
    },
    Tool {
        name: "open_file",
        description: "Opens a file in a tab beside your pane, for the person to read or edit: when they ask to \
                      see a file (a plan, a config). Markdown has a preview (Cmd-E). Their keyboard stays where \
                      it was.",
        takes: &[
            ("path", "string", "The file: absolute, or from your folder.", true),
            ("line", "integer", "The line to show.", false),
        ],
    },
];

/// Calls a live tool: what the app said, or why it could not be done.
pub(crate) fn call(name: &str, arguments: &Json, here: Option<&str>, app: Option<&App>) -> Result<String, String> {
    let task = |named: Option<String>| -> Result<TaskId, String> {
        let task = named.or_else(|| here.map(String::from)).ok_or_else(not_in_pane)?;
        TaskId::parse(&task).map_err(|e| say!("`{task}`: {e}"))
    };
    let request = match name {
        "open_space" => Request::OpenSpace { task: task(arg(arguments, "task")?)? },
        _ => {
            let (task, caller) = from_pane(here, app)?;
            match name {
                "run" => Request::Run {
                    task,
                    caller,
                    pane: pane_ref(arguments)?,
                    command: arg(arguments, "command")?.ok_or_else(|| say!("`command` is required"))?,
                    name: arg(arguments, "name")?,
                    now: yes(arguments, "show_now")?,
                },
                "wait_for_exit" => {
                    let most = MAX_WAIT.as_secs();
                    let seconds = number(arguments, "seconds")?.unwrap_or(most);
                    if seconds > most {
                        return Err(say!(
                            "wait {most} seconds at most, then call wait_for_exit again: your turn comes back to you meanwhile"
                        ));
                    }
                    Request::WaitForExit { task, pane: pane(arguments)?, seconds }
                }
                "read_pane" => {
                    let lines = number(arguments, "lines")?.unwrap_or(100);
                    if lines > MAX_READ_LINES {
                        return Err(say!("read {MAX_READ_LINES} lines at most at once"));
                    }
                    Request::ReadPane { task, caller, pane: pane_ref(arguments)?, lines }
                }
                "open_pane" => {
                    let down = match arg(arguments, "direction")?.as_deref() {
                        None | Some("right") => false,
                        Some("down") => true,
                        Some(other) => return Err(say!("`direction` is right or down, not `{other}`")),
                    };
                    Request::OpenPane { task, caller, down, cwd: arg(arguments, "cwd")?, name: arg(arguments, "name")? }
                }
                "close_pane" => Request::ClosePane { task, caller, pane: pane(arguments)? },
                "open_file" => {
                    let named = arg(arguments, "path")?.ok_or_else(|| say!("`path` is required"))?;
                    // From the agent's folder, which the server runs in.
                    let path = std::env::current_dir().map(|here| here.join(&named)).unwrap_or_else(|_| named.into());
                    let line = number(arguments, "line")?;
                    Request::OpenFile { task, caller, path: path.to_string_lossy().into_owned(), line }
                }
                _ => unreachable!("checked against TOOLS"),
            }
        }
    };
    ask(app, request, name)
}

/// Whether the agent in this pane could start one like it in a new task (`create_and_start_task`),
/// asked before the task is created: refused, in words, if not.
pub(crate) fn can_start(here: Option<&str>, app: Option<&App>) -> Result<(), String> {
    let (task, caller) = from_pane(here, app)?;
    ask(app, Request::CanStart { task, caller }, "create_and_start_task").map(|_| ())
}

/// Starts an agent like the one in this pane in `new`, the task it just created: who, and where.
pub(crate) fn start(here: Option<&str>, app: Option<&App>, new: &str) -> Result<String, String> {
    let (task, caller) = from_pane(here, app)?;
    let new = TaskId::parse(new).map_err(|e| say!("`{new}`: {e}"))?;
    ask(app, Request::Start { task, caller, new }, "create_and_start_task")
}

/// The pane's task and the pane, for a request from it.
fn from_pane(here: Option<&str>, app: Option<&App>) -> Result<(TaskId, Option<PaneId>), String> {
    let here = here.ok_or_else(not_in_pane)?;
    let task = TaskId::parse(here).map_err(|e| say!("`{here}`: {e}"))?;
    Ok((task, app.and_then(|app| app.pane)))
}

/// Asks the app `request`, for the tool `name`: what it said, or why it could not be done.
fn ask(app: Option<&App>, request: Request, name: &str) -> Result<String, String> {
    let app = app.ok_or_else(not_running)?;
    let wait = match &request {
        Request::WaitForExit { seconds, .. } => Duration::from_secs(*seconds) + ANSWER_WAIT,
        _ => ANSWER_WAIT,
    };
    match app.call(request, wait) {
        Ok(Ok(Reply::Pane { pane, handle })) => {
            // By its handle, as its tab says it; an app before handles answers its number.
            let named = handle.unwrap_or_else(|| pane.0.to_string());
            Ok(match name {
                "run" => format!(
                    "running in pane {named}, next to yours: call wait_for_exit with pane {named} to hear how it ends"
                ),
                _ => format!("opened pane {named}"),
            })
        }
        Ok(Ok(Reply::Said { text })) => Ok(text),
        Ok(Ok(_)) => Err(say!("oyez answered in a way this oyez does not know: update oyez")),
        Ok(Err(refusal)) if refusal.message == outside() && app.pane.is_some() && app.secret.is_none() => {
            Err(not_passed())
        }
        Ok(Err(refusal)) => Err(refusal.message),
        Err(ClientError::NotRunning) => Err(not_running()),
        Err(ClientError::NoAnswer) => Err(say!("oyez did not answer in time: try again")),
        Err(ClientError::Failed(why)) => Err(why),
    }
}

/// What a live tool says with oyez closed.
fn not_running() -> String {
    say!("oyez is not running, and this tool needs it open: open oyez, then call it again")
}

/// The `pane` argument, which the tool needs.
fn pane(arguments: &Json) -> Result<PaneRef, String> {
    pane_ref(arguments)?.ok_or_else(|| say!("`pane` is required"))
}

/// The `pane` argument if given: its handle (`fabu`), its address, or its number, as text or not.
fn pane_ref(arguments: &Json) -> Result<Option<PaneRef>, String> {
    match arguments.get("pane") {
        None | Some(Json::Null) => Ok(None),
        Some(Json::Str(text)) if text.trim().is_empty() => Ok(None),
        Some(Json::Str(text)) => Ok(Some(PaneRef::parse(text))),
        Some(_) => number(arguments, "pane").map(|n| n.map(|n| PaneRef::Number(PaneId(n)))),
    }
}

/// A yes or no argument: no if not given, refused if anything else.
fn yes(arguments: &Json, key: &str) -> Result<bool, String> {
    match arguments.get(key) {
        None | Some(Json::Null) => Ok(false),
        Some(Json::Bool(yes)) => Ok(*yes),
        Some(_) => Err(say!("`{key}` is true or false")),
    }
}

/// A whole number argument: `None` if not given, refused if anything else.
fn number(arguments: &Json, key: &str) -> Result<Option<u64>, String> {
    let not = || say!("`{key}` is a whole number");
    match arguments.get(key) {
        None | Some(Json::Null) => Ok(None),
        Some(Json::Int(n)) => u64::try_from(*n).map(Some).map_err(|_| not()),
        Some(Json::Float(f)) if f.fract() == 0.0 && *f >= 0.0 => Ok(Some(*f as u64)),
        Some(_) => Err(not()),
    }
}

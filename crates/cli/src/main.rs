//! `oyez`: boards and tasks from the command line (decisions.md §10). Thin: it reads the command
//! line, runs one operation from `oyez-core`, and prints the result.

mod args;

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use args::{Cli, Command};
use oyez_core::actions::{self, Action};
use oyez_core::agents::{self, Detail, Report};
use oyez_core::board::Hook;
use oyez_core::callers::{self, Secret};
use oyez_core::date::today;
use oyez_core::install::{self, Trust};
use oyez_core::json::Json;
use oyez_core::machine::Machine;
use oyez_core::protocol::{Reply, Request, Sent};
use oyez_core::settings;
use oyez_core::setup::{self, Answer, Copy, Ended, Ink, Setup};
use oyez_core::socket::{self, ClientError};
use oyez_core::space::PaneId;
use oyez_core::task::TaskId;
use oyez_core::{say, words};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // Run by agents' hooks, on every turn: it never fails one (a hook's failure can block an
    // agent), so it is read apart from every other command.
    if args.first().map(String::as_str) == Some("status") {
        status(&args[1..]);
        return ExitCode::SUCCESS;
    }
    if args.first().map(String::as_str) == Some(install::COMMAND) {
        return install_release(&args[1..]);
    }
    let cli = match args::parse(&args) {
        Ok(cli) => cli,
        Err(usage) => {
            eprintln!("oyez: {usage}");
            return ExitCode::from(2);
        }
    };
    if cli.command == Command::Help {
        for line in banner() {
            println!("{line}");
        }
        print!("{}", args::HELP);
        return ExitCode::SUCCESS;
    }
    if cli.command == Command::Mcp {
        return mcp(cli.vault.as_deref());
    }
    let done = match &cli.command {
        Command::Setup { starting } => Some(setup(cli.vault.as_deref(), *starting)),
        Command::Welcome => Some(welcome()),
        Command::Link(file) => Some(link(cli.vault.as_deref(), file)),
        Command::Open { path, line } => Some(open(path, *line)),
        Command::Send(text) => Some(send(text, cli.json)),
        _ => None,
    };
    if let Some(done) = done {
        return match done {
            Ok(code) => code,
            Err(message) => {
                eprintln!("oyez: {message}");
                ExitCode::from(1)
            }
        };
    }
    match settings::vault_root(cli.vault.as_deref()).and_then(|root| run(&root, cli)) {
        Ok((out, failed)) => {
            print!("{out}");
            if failed { ExitCode::from(1) } else { ExitCode::SUCCESS }
        }
        Err(message) => {
            eprintln!("oyez: {message}");
            ExitCode::from(1)
        }
    }
}

/// `oyez mcp`: answers an agent's MCP messages on stdin and stdout until it hangs up. In a task's
/// pane, that task is the one its tools act on when they name none.
fn mcp(vault: Option<&str>) -> ExitCode {
    let root = match settings::vault_root(vault) {
        Ok(root) => root,
        Err(message) => {
            eprintln!("oyez mcp: {message}");
            return ExitCode::from(1);
        }
    };
    let here = std::env::var("TASK_ID").ok().filter(|task| !task.is_empty());
    // The agent's pane, for the live tools: what it runs shows beside it.
    let pane = std::env::var(socket::PANE_ENV).ok().and_then(|pane| pane.parse().ok()).map(PaneId);
    let mut server = oyez_mcp::Server::new(root, today, here).with_app(app_socket(), pane, secret());
    // Settings › Agents, as the agent starts: off, no tool to open a pane; an unreadable file, on.
    let settings = home().and_then(|home| settings::load(&settings::file(&home)).ok());
    if settings.is_some_and(|settings| !settings.agents.open_panes) {
        server = server.without_panes();
    }
    match oyez_mcp::serve(std::io::stdin().lock(), std::io::stdout().lock(), &mut server) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("oyez mcp: {e}");
            ExitCode::from(1)
        }
    }
}

/// The task this pane is in: `TASK_ID`, else the branch checked out where it runs.
fn here() -> Option<String> {
    let branch = std::env::current_dir().ok().and_then(|dir| oyez_core::git::branch(&dir));
    actions::here(std::env::var("TASK_ID").ok().as_deref(), branch.as_deref())
}

/// Your home folder, to say paths under it as `~/`.
fn home() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

/// This pane's task's copies, made where missing, with what went wrong on the way.
fn task_copies(root: &Path) -> Result<(Machine, Vec<Copy>, Vec<String>), String> {
    let task = here().ok_or_else(|| say!("Run it in a task's pane, or in a copy on its branch (task/<id>)."))?;
    let machine = Machine::here(root);
    let (copies, trouble) = setup::of_task(root, &machine, &task, home().as_deref())?;
    Ok((machine, copies, trouble))
}

/// `oyez welcome`, the first task's shell's greeting (`oyez_core::welcome`): the banner, the agents
/// on this Mac to connect, several at once, connected as Settings › Agents does, then the one to
/// start on this task, the prompt it starts with shown first. Picked, the pane becomes the agent's.
fn welcome() -> Result<ExitCode, String> {
    use oyez_core::connect::{self, Hooked};
    use oyez_core::welcome::{self, Offer};
    let ink = ink();
    for line in welcome::opening(&banner(), &ink) {
        println!("{line}");
    }
    let bar = format!("{}\u{258d}{}", ink.automation, ink.reset);
    let home = std::env::var("HOME").ok().filter(|home| !home.is_empty()).map(PathBuf::from);
    let home =
        home.ok_or_else(|| say!("This Mac gives no home folder: connect your agent in Settings \u{203a} Agents."))?;
    let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into());
    let oyez = std::env::current_exe()
        .map_err(|e| say!("oyez could not tell where it is ({e}): connect your agent in Settings \u{203a} Agents."))?;
    let backups = settings::support_dir(&home).join("backups");
    // The agents are found while you say who you are.
    let finding = {
        let shell = shell.clone();
        std::thread::spawn(move || connect::find_agents(Path::new(&shell)))
    };
    let settings_file = settings::file(&home);
    let set = settings::load(&settings_file).ok().and_then(|settings| settings.username);
    // In the field already: what is set, else what GitHub, then GitLab, greet you by over ssh.
    let known = set
        .clone()
        .or_else(|| oyez_core::you::greeted_anywhere(|host| oyez_core::you::ask_ssh(&oyez_core::you::ssh_args(host))));
    let mut field = welcome::Field::username(known.as_deref());
    let welcome::Answered::Username(name) = ask(&mut field, &ink, welcome::Answered::Cancelled) else {
        return Ok(ExitCode::SUCCESS);
    };
    if name != set {
        match settings::set_username(&settings_file, name.as_deref()) {
            Ok(()) => match &name {
                Some(name) => {
                    println!("{bar} {}\u{2713} tasks you start are assigned to {name}{}", ink.secondary, ink.reset)
                }
                None => println!(
                    "{bar} {}\u{2713} no username set: tasks you start are assigned to no one{}",
                    ink.secondary, ink.reset
                ),
            },
            Err(e) => {
                println!("{bar} {}\u{d7} {}{}", ink.failed, say!("your username could not be kept: {e}"), ink.reset)
            }
        }
    }
    println!();
    let found = finding.join().unwrap_or_default();
    let offer = |profile: connect::Profile| {
        let agent = found.iter().find(|agent| agent.harness == profile.harness);
        // Its hooks running another `oyez` (the app's, a build moved) still reach this app: a
        // pane says which. Connected; Settings › Agents brings it up to date.
        let connected = matches!(profile.linked(&oyez), Ok(Hooked::Yes | Hooked::Stale));
        Offer {
            program: agent.and_then(|agent| agent.program.clone()),
            version: agent.and_then(|agent| agent.version.clone()),
            connected,
            profile,
        }
    };
    let mut offers: Vec<Offer> = connect::offered(&home, &found).into_iter().map(offer).collect();
    let missing: Vec<_> = found
        .iter()
        .filter(|agent| agent.program.is_none() && !offers.iter().any(|offer| offer.profile.harness == agent.harness))
        .map(|agent| agent.harness)
        .collect();
    if offers.is_empty() {
        println!(
            "{bar} {}No agent found on this Mac: oyez looked for claude, pi and codex on your PATH.{}",
            ink.secondary, ink.reset
        );
        println!("{bar} {}Install one, then run oyez welcome again.{}", ink.secondary, ink.reset);
        return Ok(ExitCode::SUCCESS);
    }
    let mut menu = welcome::Menu::connect(&offers, &missing, Some(&home));
    if menu.asks() {
        let welcome::Outcome::Chosen(chosen) = ask(&mut menu, &ink, welcome::Outcome::Cancelled) else {
            return Ok(ExitCode::SUCCESS);
        };
        for index in chosen {
            let offer = &mut offers[index];
            let (title, folder) =
                (offer.profile.harness.title(), oyez_core::paths::tilde(&offer.profile.folder, Some(&home)));
            match offer.profile.link(&oyez, &backups, offer.program.as_deref()) {
                Ok(()) => {
                    println!(
                        "{bar} {}\u{2713} {title}, {folder}: connected; Settings \u{203a} Agents takes it out exactly{}",
                        ink.secondary, ink.reset
                    );
                    offer.connected = true;
                }
                Err(why) => println!("{bar} {}\u{d7} {title}, {folder}: {why}{}", ink.failed, ink.reset),
            }
        }
    } else {
        for line in menu.lines(&ink, true) {
            println!("{line}");
        }
    }
    let startable: Vec<&Offer> = offers.iter().filter(|offer| offer.connected && offer.program.is_some()).collect();
    if startable.is_empty() {
        println!(
            "{bar} {}Connect one in Settings \u{203a} Agents, then type its name here and say go.{}",
            ink.secondary, ink.reset
        );
        return Ok(ExitCode::SUCCESS);
    }
    let task_file = std::env::var("TASK_FILE").ok().filter(|file| !file.is_empty());
    let task_file = task_file.ok_or_else(|| say!("Run it in a task's pane: its agent is started on its task."))?;
    let prompt = welcome::prompt(Path::new(&task_file));
    println!();
    let mut menu = welcome::Menu::start(&startable, &prompt, Some(&home));
    let welcome::Outcome::Chosen(chosen) = ask(&mut menu, &ink, welcome::Outcome::Cancelled) else {
        println!("{bar} {}Type claude, codex or pi here when you like, and say go.{}", ink.secondary, ink.reset);
        return Ok(ExitCode::SUCCESS);
    };
    let Some(&chosen) = chosen.first() else { return Ok(ExitCode::SUCCESS) };
    let launch = welcome::launch(startable[chosen], &prompt).ok_or_else(|| {
        say!("Its program is not where it was found: look for agents again in Settings \u{203a} Agents.")
    })?;
    println!("{bar} {}starting {}{}", ink.secondary, startable[chosen].profile.harness.title(), ink.reset);
    // The brief beside it, as markdown: what it reads is this file (David, 12 December 2026).
    if let Err(why) = open(&task_file, None) {
        println!("{bar} {}{}{}", ink.secondary, say!("the brief is not shown beside: {why}"), ink.reset);
    }
    use std::os::unix::process::CommandExt;
    // The pane becomes the agent's: it ends, your shell's prompt is back.
    let failed = std::process::Command::new(&launch.program).args(&launch.args).envs(launch.env).exec();
    Err(say!("{} would not start: {}.", launch.program.display(), words::disk(&failed)))
}

/// Asks `asked` (a menu, a field) and takes keys until it is answered: drawn in place, the
/// terminal without its line editing or echo meanwhile, given back as it was however it ends. Not
/// in a terminal, it ends `cancelled`, said.
fn ask<A: oyez_core::welcome::Asked>(asked: &mut A, ink: &Ink, cancelled: A::Answer) -> A::Answer {
    use std::io::{Read, Write};
    let Some(_keys) = Keys::take() else {
        // Never silent: what it could not ask is said.
        eprintln!(
            "oyez: {}",
            say!("welcome asks in a terminal: run it in one, or connect your agent in Settings \u{203a} Agents.")
        );
        return cancelled;
    };
    let columns = window().0.max(1);
    let mut out = std::io::stdout();
    // Rows a line takes on screen: a long one wraps.
    let rows = |line: &String| visible(line).chars().count().max(1).div_ceil(columns);
    // Its question once; the rest drawn again in place, `drawn` the screen rows it takes.
    for line in &asked.lines(ink, false)[..asked.question_len()] {
        let _ = write!(out, "{line}\r\n");
    }
    let mut drawn = 0;
    let mut draw = |asked: &A, ended: bool, out: &mut std::io::Stdout| {
        let lines = asked.lines(ink, ended);
        let body = &lines[asked.question_len()..];
        if drawn > 0 {
            let _ = write!(out, "\x1b[{drawn}A\r\x1b[J");
        }
        for line in body {
            let _ = write!(out, "{line}\r\n");
        }
        drawn = body.iter().map(rows).sum();
        let _ = out.flush();
    };
    let _ = write!(out, "\x1b[?25l");
    draw(asked, false, &mut out);
    let mut bytes = [0u8; 64];
    let ended = loop {
        let read = match std::io::stdin().read(&mut bytes) {
            Ok(0) | Err(_) => break cancelled,
            Ok(read) => read,
        };
        if let Some(answer) = asked.take(&bytes[..read]) {
            break answer;
        }
        draw(asked, false, &mut out);
    };
    draw(asked, true, &mut out);
    let _ = write!(out, "\x1b[?25h");
    let _ = out.flush();
    ended
}

/// `line` without its colours: what takes room on screen.
fn visible(line: &str) -> String {
    let mut seen = String::new();
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            chars.by_ref().find(|c| c.is_ascii_alphabetic());
        } else {
            seen.push(c);
        }
    }
    seen
}

/// The terminal taking keys one at a time, unechoed (`stty`), for a menu: given back as it was
/// when dropped.
struct Keys {
    saved: String,
}

impl Keys {
    fn take() -> Option<Keys> {
        use std::io::IsTerminal;
        if !std::io::stdin().is_terminal() {
            return None;
        }
        // Given the terminal: `output` alone hands `stty` no input, so nothing to read or set.
        let stty = |args: &[&str]| {
            let mut stty = std::process::Command::new("stty");
            stty.args(args).stdin(std::process::Stdio::inherit());
            stty.output().ok().filter(|done| done.status.success())
        };
        let saved = String::from_utf8(stty(&["-g"])?.stdout).ok()?.trim().to_string();
        stty(&["-icanon", "-echo", "-isig", "min", "1", "time", "0"])?;
        Some(Keys { saved })
    }
}

impl Drop for Keys {
    fn drop(&mut self) {
        let _ = std::process::Command::new("stty").arg(&self.saved).status();
    }
}

/// The box `--help` opens with (`oyez_core::banner`), in a terminal only: a script or an agent
/// reading the help gets its words alone.
fn banner() -> Vec<String> {
    use std::io::IsTerminal;
    if !std::io::stdout().is_terminal() {
        return Vec::new();
    }
    let (columns, cell) = window();
    let var = |name: &str| std::env::var(name).ok().filter(|value| !value.is_empty());
    let terminal = oyez_core::banner::Terminal {
        columns,
        cell,
        term: var("TERM"),
        program: var("TERM_PROGRAM"),
        colour: var("COLORTERM"),
    };
    oyez_core::banner::header(&terminal, env!("CARGO_PKG_VERSION"))
}

/// The terminal's width in columns, and a cell's size in pixels when it says (most do: oyez,
/// Ghostty, kitty, iTerm2, WezTerm), from the kernel: no question asked of the terminal, no wait.
fn window() -> (usize, Option<(f32, f32)>) {
    #[repr(C)]
    #[derive(Default)]
    struct Winsize {
        rows: u16,
        columns: u16,
        width: u16,
        height: u16,
    }
    #[cfg(target_os = "macos")]
    const TIOCGWINSZ: u64 = 0x4008_7468;
    #[cfg(not(target_os = "macos"))]
    const TIOCGWINSZ: u64 = 0x5413;
    unsafe extern "C" {
        fn ioctl(fd: i32, request: u64, ...) -> i32;
    }
    let mut size = Winsize::default();
    // SAFETY: `size` is a valid `struct winsize` (four `unsigned short`) for the kernel to fill.
    if unsafe { ioctl(1, TIOCGWINSZ, &mut size as *mut Winsize) } != 0 || size.columns == 0 {
        // Not said: the help's own width.
        return (80, None);
    }
    let cell = (size.width > 0 && size.height > 0 && size.rows > 0)
        .then(|| (f32::from(size.width) / f32::from(size.columns), f32::from(size.height) / f32::from(size.rows)));
    (usize::from(size.columns), cell)
}

/// The colours `oyez` writes its lines in: a terminal's where one shows them, none for an agent or
/// a script reading the output.
fn ink() -> Ink {
    use std::io::IsTerminal;
    if std::io::stdout().is_terminal() { Ink::terminal() } else { Ink::plain() }
}

/// Runs a setup command in its copy through your login shell, as hooks run, in this terminal:
/// what it prints shows as it prints it, and it can ask you things.
fn exec(machine: &Machine, copy: &Copy, hook: &Hook) -> Ended {
    let started = std::time::Instant::now();
    let Some((shell, args)) = machine.hooks_shell.split_first() else {
        return Ended { exit: Err(say!("this Mac has no shell to run it in")), took: started.elapsed() };
    };
    let status = std::process::Command::new(shell)
        .args(args)
        .arg(&hook.cmd)
        .current_dir(&copy.dir)
        .env(oyez_core::setup::MAIN_CHECKOUT, &copy.main_checkout)
        .env(oyez_core::setup::REPO, &copy.name)
        .status();
    let exit = status.map(|status| status.code()).map_err(|e| say!("{shell} would not start: {}", words::disk(&e)));
    Ended { exit, took: started.elapsed() }
}

/// `oyez setup`: sets this pane's task's copies up as `repos.yml` says, before your eyes, and says
/// what they lack; a new task's first pane runs it before your shell. A command never trusted is
/// asked about here, and skipped where nothing can be asked. Fails when a command did.
fn setup(vault: Option<&str>, starting: Option<oyez_core::agents::Harness>) -> Result<ExitCode, String> {
    use std::io::{BufRead, IsTerminal, Write};
    let root = settings::vault_root(vault)?;
    let (machine, copies, trouble) = task_copies(&root)?;
    // What you trusted, unreadable: nothing trusted, each command asked about.
    let trust = oyez_core::hook_trust::load(&root).unwrap_or_default();
    let ink = ink();
    let bar = setup::bar(&ink);
    let terminal = std::io::stdin().is_terminal();
    let ask = |copy: &Copy, hook: &Hook, out: &mut dyn Write| {
        let secondary = (&ink.secondary, &ink.reset);
        if !terminal {
            let _ = writeln!(out, "{bar} {}not asked: no terminal to ask in, so not run{}", secondary.0, secondary.1);
            return Answer::No;
        }
        let _ = write!(out, "{bar} {}new here: run it? y yes \u{b7} a always \u{b7} n no{} ", secondary.0, secondary.1);
        let _ = out.flush();
        let mut said = String::new();
        let _ = std::io::stdin().lock().read_line(&mut said);
        match said.trim() {
            "a" | "always" => {
                let trusted = oyez_core::hook_trust::Trusted::setup(&copy.repo, &hook.cmd);
                if let Err(e) = oyez_core::hook_trust::trust(&root, &trusted) {
                    let said = say!("not kept as trusted ({e}): it is asked about next time");
                    let _ = writeln!(out, "{bar} {}\u{d7} {said}{}", ink.failed, ink.reset);
                }
                Answer::Always
            }
            "y" | "yes" => Answer::Yes,
            _ => Answer::No,
        }
    };
    // What a copy lacks, unreadable (git said no): none offered, nothing else stops.
    let lacks = |copy: &Copy| setup::missing_in(&copy.main_checkout, &copy.dir).unwrap_or_default();
    let trusted = |copy: &Copy, hook: &Hook| trust.trusts_setup(&copy.repo, &hook.cmd);
    let mut out = std::io::stdout().lock();
    let repos_file = oyez_core::paths::tilde(&root.join(oyez_core::repos_file::FILE), home().as_deref());
    let starting = starting.map(oyez_core::agents::Harness::title);
    let task = Setup { copies: &copies, trouble: &trouble, repos_file: &repos_file, starting };
    let done = setup::run(&task, &ink, trusted, ask, |copy, hook| exec(&machine, copy, hook), lacks, &mut out)
        .map_err(unwritten)?;
    Ok(if done.failed > 0 { ExitCode::from(1) } else { ExitCode::SUCCESS })
}

/// This terminal would not take what oyez writes (it closed, a pipe broke).
fn unwritten(e: std::io::Error) -> String {
    say!("oyez could not write to this terminal: {}.", words::disk(&e))
}

/// `oyez link <file>`: links `file` of your checkout into the copy you are in (the task's only one,
/// elsewhere in its pane), and adds the line that does it to `repos.yml`, trusted, so every task's
/// copy of that repo gets it. Said as setup says what it runs.
fn link(vault: Option<&str>, file: &str) -> Result<ExitCode, String> {
    use std::io::Write;
    let root = settings::vault_root(vault)?;
    let (machine, copies, _) = task_copies(&root)?;
    let cwd = std::env::current_dir()
        .map_err(|_| say!("The folder this terminal is in is gone: cd into the copy again, then run it there."))?;
    let real = |path: &Path| path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let inside = copies.iter().find(|copy| cwd.starts_with(real(&copy.dir)));
    let copy = match (inside, copies.as_slice()) {
        (Some(copy), _) | (None, [copy]) => copy,
        (None, []) => return Err(say!("This task has no copy of a repo, so there is nothing to link into.")),
        (None, _) => {
            let names: Vec<&str> = copies.iter().map(|copy| copy.name.as_str()).collect();
            return Err(say!("This task has several copies: run it in the one it is for ({}).", names.join(", ")));
        }
    };
    // Named from where you are in the copy, as the shell would.
    let below = cwd.strip_prefix(real(&copy.dir)).unwrap_or(Path::new(""));
    let named = below.join(file);
    let inside =
        named.components().all(|part| matches!(part, std::path::Component::Normal(_) | std::path::Component::CurDir));
    if !inside {
        return Err(say!("{file} is not inside the repo: name a file in it, like .env or config/keys.json."));
    }
    let file = named.to_string_lossy().into_owned();
    if !copy.main_checkout.join(&file).exists() {
        return Err(say!("Your checkout has no {file} ({}): name a file that is there.", copy.main_said));
    }
    let line = setup::link_line(&file);
    oyez_core::repos_file::add_setup(&root, &copy.repo, &line)?;
    let trusted = oyez_core::hook_trust::Trusted::setup(&copy.repo, &line);
    // Added, and not kept as trusted: asked about the next time setup runs it, as any.
    let untrusted = oyez_core::hook_trust::trust(&root, &trusted).err();
    let hook = Hook { name: None, cmd: line };
    let ink = ink();
    let mut out = std::io::stdout().lock();
    let written = |out: &mut std::io::StdoutLock, text: &str| out.write_all(text.as_bytes()).map_err(unwritten);
    written(&mut out, &setup::announced(&ink, copy, &hook))?;
    out.flush().map_err(unwritten)?;
    let (ended, ok) = setup::ended_line(&ink, &exec(&machine, copy, &hook));
    written(&mut out, &ended)?;
    let repos_file = oyez_core::paths::tilde(&root.join(oyez_core::repos_file::FILE), home().as_deref());
    let (bar, secondary, reset) = (setup::bar(&ink), &ink.secondary, &ink.reset);
    let said = format!("{bar} {secondary}every new copy of {} links it:{reset} {repos_file}\n\n", copy.name);
    written(&mut out, &said)?;
    if let Some(e) = untrusted {
        let said = say!("not kept as trusted ({e}): it is asked about next time");
        written(&mut out, &format!("{bar} {}\u{d7} {said}{reset}\n", ink.failed))?;
    }
    Ok(if ok { ExitCode::SUCCESS } else { ExitCode::from(1) })
}

/// Opens `path` in a tab of this pane's space (`oyez open`): read from where `oyez` runs, refused if
/// it is not there or outside a task's pane.
fn open(path: &str, line: Option<u32>) -> Result<ExitCode, String> {
    let var = |name: &str| std::env::var(name).ok().filter(|value| !value.is_empty());
    let outside = || say!("oyez open shows a file in a task's space: run it in a task's pane in oyez.");
    let task = var("TASK_ID").and_then(|task| TaskId::parse(&task).ok()).ok_or_else(outside)?;
    let caller = var(socket::PANE_ENV).and_then(|pane| pane.parse::<u64>().ok()).map(PaneId);
    let here = std::env::current_dir().map_err(|_| {
        say!("The folder this terminal is in is gone: cd into a folder that is there, then run it again.")
    })?;
    let path = here.join(path);
    if !path.is_file() {
        return Err(say!("There is no file at {}.", path.display()));
    }
    let request =
        Request::OpenFile { task, caller, path: path.to_string_lossy().into_owned(), line: line.map(u64::from) };
    ask_app(request).map(|_| ExitCode::SUCCESS)
}

/// Types `text` into this task's agent's pane and sends it (`oyez send`), from its pane or a
/// column's hook: says who got it, in which task and pane, so whoever sent it can say so; refused
/// outside a task, and failing when it could not, so a hook says so.
fn send(text: &str, json: bool) -> Result<ExitCode, String> {
    let outside = || {
        say!(
            "oyez send types into a task's agent: run it in a task's pane or hook in oyez, or name the task, \
             TASK_ID=<id> oyez send ..."
        )
    };
    let task = std::env::var("TASK_ID").ok().and_then(|task| TaskId::parse(&task).ok()).ok_or_else(outside)?;
    let said = match ask_app(Request::Send { task: task.clone(), text: text.to_string() })? {
        Reply::Sent { agent, pane } => oyez_core::output::sent(&agent, &task, pane, json),
        // An app before it says its words alone.
        _ if json => format!("{}\n", Json::object([("sent", Json::Bool(true)), ("task", Json::str(task.as_str()))])),
        Reply::Said { text } => format!("{text} in {task}\n"),
        _ => format!("sent in {task}\n"),
    };
    print!("{said}");
    Ok(ExitCode::SUCCESS)
}

/// The secret of the pane or hook this runs in (`OYEZ_SECRET`): what proves to the app it is one.
fn secret() -> Option<Secret> {
    std::env::var(callers::SECRET_ENV).ok().and_then(|secret| Secret::parse(&secret))
}

/// Asks the app that owns this pane (`oyez open`, `oyez send`), from its task's vault and with its
/// secret: what it answered, or why not.
fn ask_app(request: Request) -> Result<Reply, String> {
    let vault = std::env::var("OYEZ_VAULT").ok().filter(|vault| !vault.is_empty()).map(PathBuf::from);
    match socket::call(&app_socket(), &Sent { vault, secret: secret(), request }, APP_WAIT) {
        Ok(Ok(reply)) => Ok(reply),
        Ok(Err(refused)) => Err(refused.message),
        Err(ClientError::NotRunning) => Err(say!("oyez is not running: open it, then run this again.")),
        Err(failed) => Err(failed.to_string()),
    }
}

/// How long `oyez open` and `oyez send` wait for the app to answer: it answers at once.
const APP_WAIT: Duration = Duration::from_secs(5);

/// Where the app that owns this pane listens: `OYEZ_SOCKET`, else where an app listens by
/// default.
fn app_socket() -> PathBuf {
    std::env::var(socket::SOCKET_ENV).ok().filter(|path| !path.is_empty()).map(PathBuf::from).unwrap_or_else(|| {
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let support = home.map_or_else(std::env::temp_dir, |home| settings::support_dir(&home));
        socket::default_path(&support, &std::env::temp_dir())
    })
}

/// The most of a hook's payload `oyez status` reads, and how long it waits for it: a hook that
/// sends nothing, or never closes stdin, does not hold it up.
const MAX_PAYLOAD: u64 = 64 * 1024;
const PAYLOAD_WAIT: Duration = Duration::from_millis(100);

/// The JSON an agent's hook sent on stdin, if it sent any: never read from a terminal.
fn hook_payload() -> Option<Json> {
    use std::io::{IsTerminal, Read};
    if std::io::stdin().is_terminal() {
        return None;
    }
    let (sent, read) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut text = String::new();
        let _ = std::io::stdin().take(MAX_PAYLOAD).read_to_string(&mut text);
        let _ = sent.send(text);
    });
    let text = read.recv_timeout(PAYLOAD_WAIT).ok()?;
    Json::parse(text.trim()).ok()
}

/// How long `oyez status` waits for the app: a stuck app never stalls an agent's hook.
const STATUS_TIMEOUT: Duration = Duration::from_millis(200);

/// `oyez status working | waiting | done` (decisions.md §7): tells the app that owns this pane
/// what its agent is doing. Outside a task's pane, or with no app running, it does nothing, at
/// once, silently: the hooks are global. What is wrong is said on stderr, never as a failure.
/// At a turn's start, what the app answers (its task's news) is printed for the harness to read.
/// `oyez install-release`: this release's own updater (`core::install`) put to the DMG of a
/// release after it, with a release's trust, as each release's review asks every release before it
/// (`xtask release --upgrades`). Exit 1 on any refusal, never 2, which says a command unknown.
fn install_release(args: &[String]) -> ExitCode {
    let scratch = std::env::temp_dir().join(format!("oyez-install-release-{}", std::process::id()));
    let installed = install::asked(args).and_then(|asked| {
        install::install_from(&asked.dmg, &asked.sha256, asked.version, &asked.app, &Trust::release(), &scratch)
            .map_err(|why| say!("oyez could not update: {why}"))
    });
    let _ = std::fs::remove_dir_all(&scratch);
    match installed {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("{why}");
            ExitCode::from(1)
        }
    }
}

fn status(args: &[String]) {
    let Some((word, flags)) = args.split_first() else {
        eprintln!("oyez status: {}", say!("say working, waiting or done"));
        return;
    };
    // `running`: a command the agent runs in its own shell; it is working, with that command.
    let running = word == "running";
    let Some(report) = (if running { Some(Report::Working) } else { Report::parse(word) }) else {
        eprintln!("oyez status: {}", say!("say working, waiting or done, not `{word}`"));
        return;
    };
    let mut said = Detail::default();
    let mut flags = flags.iter();
    while let Some(flag) = flags.next() {
        // A turn starts (pi's `before_agent_start`): its task's news is printed. Takes no value.
        if flag == "--turn" {
            said.turn = true;
            continue;
        }
        let value = flags.next().cloned();
        let number = || {
            let read = value.as_deref().and_then(|value| value.parse::<i64>().ok());
            if read.is_none() {
                let value = value.as_deref().unwrap_or("nothing");
                eprintln!("oyez status: {}", say!("{flag} takes a number, not {value}"));
            }
            read
        };
        match flag.as_str() {
            "--harness" => said.harness = value,
            "--session" => said.session = value,
            // How to bring the session back, `{session}` for it: what oyez types after a relaunch.
            "--resume" => said.resume = value,
            "--message" => said.message = value,
            "--command" => said.command = value,
            // Said by a pi extension written before the command log went (revamp item 3): let be.
            "--cwd" => {}
            "--ended" => said.ended = value,
            "--exit" => said.exit = number().and_then(|exit| i32::try_from(exit).ok()),
            "--duration-ms" => said.duration_ms = number().and_then(|ms| u64::try_from(ms).ok()),
            other => {
                eprintln!(
                    "oyez status: {}",
                    say!(
                        "`{other}` is not one of --harness, --session, --resume, --message, --command, --cwd, \
                         --ended, --exit, --duration-ms, --turn"
                    )
                );
                return;
            }
        }
    }
    let var = |name: &str| std::env::var(name).ok().filter(|value| !value.is_empty());
    let (Some(task), Some(pane)) = (var("TASK_ID"), var(socket::PANE_ENV)) else { return };
    let (Ok(task), Ok(pane)) = (TaskId::parse(&task), pane.parse::<u64>()) else {
        eprintln!("oyez status: {}", say!("TASK_ID `{task}` and OYEZ_PANE `{pane}` do not name a pane"));
        return;
    };
    let path = app_socket();
    // What the hook sent on stdin (Claude Code and Codex send JSON); what was said with flags wins.
    let payload = hook_payload();
    // A notification that does not wait on you (Claude's idle reminder) changes nothing.
    if report == Report::NeedsYou && payload.as_ref().is_some_and(|payload| !agents::waits_on_you(payload)) {
        return;
    }
    let payload = payload.map(|payload| agents::from_payload(&payload)).unwrap_or_default();
    let harness = said.harness.or(payload.harness);
    // A command is the one starting (`running`); after a tool runs, its payload still names it.
    let command = said.command.or(payload.command).filter(|_| running);
    // At a turn's start, its task's news comes back, printed as the harness reads it.
    let turn = said.turn || payload.turn;
    let printed_for = harness.clone();
    let detail = Detail {
        harness,
        session: said.session.or(payload.session),
        // oyez runs in its agent's environment: the profiles it was started in come back with it.
        resume: said.resume.map(|resume| agents::in_profiles(&resume, var)),
        message: said.message.or(payload.message),
        command,
        ended: said.ended.or(payload.ended),
        exit: said.exit.or(payload.exit),
        duration_ms: said.duration_ms.or(payload.duration_ms),
        turn,
    };
    let request = Request::Status { task, pane: PaneId(pane), report, detail };
    // Its pane's vault: the app finds the agent there, then its task and pane (several vaults).
    let sent = Sent { vault: var("OYEZ_VAULT").map(PathBuf::from), secret: secret(), request };
    match socket::call(&path, &sent, STATUS_TIMEOUT) {
        Ok(Ok(Reply::Said { text })) if turn => {
            print!("{}", oyez_core::news::for_harness(printed_for.as_deref(), &text))
        }
        Ok(Ok(_)) | Err(ClientError::NotRunning) => {}
        Ok(Err(refused)) => eprintln!("oyez status: {refused}"),
        Err(failed) => eprintln!("oyez status: {failed}"),
    }
}

/// Does what `cli` asks of the vault at `root`: its answer, and whether it is a failure (`oyez
/// check` finding a mistake), for the exit code.
fn run(root: &Path, cli: Cli) -> Result<(String, bool), String> {
    let Command::Act(action) = cli.command else { return Ok((args::HELP.to_string(), false)) };
    // A task command naming none: the task of the pane it runs in, else of the branch checked out
    // there.
    let here = || {
        let branch = std::env::current_dir().ok().and_then(|dir| oyez_core::git::branch(&dir));
        actions::here(std::env::var("TASK_ID").ok().as_deref(), branch.as_deref())
    };
    let action = match action {
        Action::TaskShow { task: None } => Action::TaskShow { task: here() },
        Action::TaskPath { task: None } => Action::TaskPath { task: here() },
        Action::TaskSection { name, task: None } => Action::TaskSection { name, task: here() },
        Action::TaskNew { title, board, status, id, spec, repos, from: None } => {
            Action::TaskNew { title, board, status, id, spec, repos, from: here() }
        }
        action => action,
    };
    let done = actions::perform(root, action, cli.json, &today())?;
    if let Some(problems) = done.problems {
        eprint!("{problems}");
    }
    Ok((done.out, done.failed))
}

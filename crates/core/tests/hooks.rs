//! The hooks runner on real processes: `/bin/sh -c` stands in for your login shell.

mod common;

use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use common::TempDir;
use oyez_core::hooks::{Outcome, Place, Runner, Step, Watch, run_all, run_watched, steps};

fn runner(timeout: Duration) -> Runner {
    Runner {
        shell: "/bin/sh".into(),
        shell_args: vec!["-c".into()],
        env: vec![("TASK_ID".into(), "fix-auth".into())],
        timeout,
    }
}

fn here(dir: &TempDir) -> Vec<Place> {
    vec![Place { dir: dir.0.clone(), repo: None }]
}

fn hooks(commands: &[&str]) -> Vec<oyez_core::board::Hook> {
    commands.iter().map(|c| oyez_core::board::Hook { name: None, cmd: c.to_string() }).collect()
}

#[test]
fn hooks_run_in_order_with_the_task_s_environment_and_their_tail_kept() {
    let dir = TempDir::new();
    let mut told = Vec::new();
    let ran = run_all(
        steps(&hooks(&["echo one", "echo \"task $TASK_ID\""]), &here(&dir)),
        &runner(Duration::from_secs(10)),
        |ran| told.push(ran.step.command.clone()),
    );
    assert_eq!(ran.iter().map(|r| r.outcome.clone()).collect::<Vec<_>>(), [Outcome::Ok, Outcome::Ok]);
    assert_eq!((ran[0].tail.as_str(), ran[1].tail.as_str()), ("one", "task fix-auth"));
    assert_eq!(told, ["echo one", "echo \"task $TASK_ID\""], "told as each ends");
}

#[test]
fn a_hook_writes_to_a_terminal_its_output_watched_as_it_comes_its_tail_plain() {
    use std::sync::{Arc, Mutex};
    let dir = TempDir::new();
    let seen = Arc::new(Mutex::new(Vec::<u8>::new()));
    let watch = Watch {
        columns: 123,
        out: Arc::new({
            let seen = seen.clone();
            move |bytes: &[u8]| seen.lock().unwrap().extend_from_slice(bytes)
        }),
    };
    let step = steps(
        &hooks(&["test -t 1 && echo tty; tput cols; printf '\\033[32mok\\033[0m\\n'; printf 'one\\rtwo\\n' >&2"]),
        &here(&dir),
    );
    let ran = run_watched(step[0].clone(), &runner(Duration::from_secs(10)), Some(&watch));
    assert_eq!(ran.outcome, Outcome::Ok);
    let seen = String::from_utf8(seen.lock().unwrap().clone()).unwrap();
    assert_eq!(seen, "tty\r\n123\r\n\x1b[32mok\x1b[0m\r\none\rtwo\r\n", "as a terminal shows it, colours kept");
    assert_eq!(ran.tail, "tty\n123\nok\ntwo", "its tail as text: what results and agents read");
}

#[test]
fn the_first_failure_stops_the_rest() {
    let dir = TempDir::new();
    let ran = run_all(
        steps(&hooks(&["echo a", "echo broke >&2; exit 3", "touch never"]), &here(&dir)),
        &runner(Duration::from_secs(10)),
        |_| {},
    );
    let outcomes: Vec<Outcome> = ran.iter().map(|r| r.outcome.clone()).collect();
    assert_eq!(outcomes, [Outcome::Ok, Outcome::Failed(Some(3)), Outcome::NotRun]);
    assert_eq!(ran[1].tail, "broke", "its error output too");
    assert!(!dir.0.join("never").exists());
}

#[test]
fn a_command_of_several_lines_runs_as_one_script() {
    let dir = TempDir::new();
    let board = "hooks:\n  on_status:\n    done:\n      - |\n        n=0\n        for i in 1 2 3; do\n          n=$((n + i))\n        done\n        echo \"$n\"\n        exit 4\n      - touch never\n";
    let config = oyez_core::board::BoardConfig::from_raw(board).unwrap();
    let done = oyez_core::hooks::hooks_for(&config, None, "done");
    let ran = run_all(steps(&done, &here(&dir)), &runner(Duration::from_secs(10)), |_| {});
    assert_eq!((ran[0].outcome.clone(), ran[0].tail.as_str()), (Outcome::Failed(Some(4)), "6"), "its variables shared");
    assert_eq!(ran[1].outcome, Outcome::NotRun);
}

#[test]
fn a_hook_that_hangs_is_stopped_with_all_it_started() {
    let dir = TempDir::new();
    let pid = dir.0.join("pid");
    let hang = format!("sleep 30 & echo $! > '{}'; wait", pid.display());
    let started = Instant::now();
    let ran = run_all(steps(&hooks(&[&hang, "touch after"]), &here(&dir)), &runner(Duration::from_millis(500)), |_| {});
    assert!(started.elapsed() < Duration::from_secs(5), "{:?}", started.elapsed());
    assert_eq!((ran[0].outcome.clone(), ran[1].outcome.clone()), (Outcome::TimedOut, Outcome::NotRun));
    let sleeper: i32 = fs::read_to_string(&pid).unwrap().trim().parse().unwrap();
    // SAFETY: a signal 0 only asks whether the process is there.
    let alive = (0..50).all(|_| {
        std::thread::sleep(Duration::from_millis(20));
        unsafe { libc_kill(sleeper, 0) == 0 }
    });
    assert!(!alive, "the job it started went with it");
}

unsafe extern "C" {
    #[link_name = "kill"]
    fn libc_kill(pid: i32, signal: i32) -> i32;
}

#[test]
fn several_repos_each_run_every_hook_in_their_own_worktree() {
    let dir = TempDir::new();
    let (api, web) = (dir.0.join("api"), dir.0.join("web"));
    fs::create_dir_all(&api).unwrap();
    fs::create_dir_all(&web).unwrap();
    let places = vec![
        Place { dir: api.clone(), repo: Some("api".into()) },
        Place { dir: web.clone(), repo: Some("web".into()) },
    ];
    let ran = run_all(steps(&hooks(&["pwd", "echo $REPO"]), &places), &runner(Duration::from_secs(10)), |_| {});
    let tails: Vec<String> = ran.iter().map(|r| r.tail.clone()).collect();
    let real = |path: &PathBuf| path.canonicalize().unwrap().display().to_string();
    assert_eq!(tails, [real(&api), real(&web), "api".into(), "web".into()]);
}

#[test]
fn a_hook_whose_place_is_gone_says_it_could_not_start() {
    let missing = vec![Place { dir: "/nowhere/at/all".into(), repo: Some("api".into()) }];
    let ran = run_all(steps(&hooks(&["true", "true"]), &missing), &runner(Duration::from_secs(10)), |_| {});
    assert!(
        matches!(&ran[0].outcome, Outcome::NotStarted(why) if why == "the all folder it runs in is not there"),
        "{:?}",
        ran[0].outcome
    );
    assert_eq!(ran[1].outcome, Outcome::NotRun);
    let _ = Step { command: String::new(), name: None, place: missing[0].clone() };
}

/// This Mac, all of it in `dir`: its task folders, its clones (none), `/bin/sh` for hooks, and its
/// default hooks.
fn machine(dir: &TempDir) -> oyez_core::machine::Machine {
    oyez_core::machine::Machine {
        work: dir.0.join("work"),
        clones: dir.0.join("repos.json"),
        hooks_shell: vec!["/bin/sh".into(), "-c".into()],
        hook_defaults: dir.0.join("hooks.yml"),
        found_in: None,
    }
}

fn run(column: &str, config: &str) -> oyez_core::hooks::Run {
    oyez_core::hooks::Run {
        board: "b".into(),
        task: oyez_core::task::TaskId::parse("fix-auth").unwrap(),
        status: column.into(),
        config: oyez_core::board::BoardConfig::from_raw(config).unwrap(),
        repos: Vec::new(),
    }
}

#[test]
fn a_column_s_hooks_are_prepared_in_the_task_s_folder_then_run_one_by_one() {
    use oyez_core::hooks::prepare;
    let dir = TempDir::new();
    let vault = dir.0.join("vault");
    fs::create_dir_all(&vault).unwrap();
    let config = "columns: [todo, doing, done]\nhooks:\n  on_status:\n    doing: [\"pwd > $OYEZ_VAULT/ran-in; echo $TASK_ID $BOARD >> $OYEZ_VAULT/ran-in\"]\n    done:\n      - name: tests\n        cmd: touch $OYEZ_VAULT/first\n      - touch $OYEZ_VAULT/second\n      - exit 4\n";
    let doing = prepare(&vault, &machine(&dir), &run("doing", config));
    assert_eq!((doing.hooks.len(), &doing.trouble), (1, &None));
    let ran = doing.run_hook(0);
    assert!(ran.iter().all(|ran| ran.outcome == Outcome::Ok), "{ran:?}");
    let written = fs::read_to_string(vault.join("ran-in")).unwrap();
    let folder = dir.0.join("work/b/fix-auth").canonicalize().unwrap();
    assert_eq!(written, format!("{}\nfix-auth b\n", folder.display()), "in its folder, made, with its environment");
    let done = prepare(&vault, &machine(&dir), &run("done", config));
    let titles: Vec<String> = done.hooks.iter().map(|hook| hook.title()).collect();
    assert_eq!(titles, ["tests", "touch $OYEZ_VAULT/second", "exit 4"]);
    assert_eq!(done.run_hook(0).len(), 1);
    assert!(vault.join("first").exists() && !vault.join("second").exists(), "only the hook asked for runs");
    assert_eq!(done.run_hook(2)[0].outcome, Outcome::Failed(Some(4)));
    // This Mac's defaults, for a column the board says nothing of.
    fs::write(dir.0.join("hooks.yml"), "hooks:\n  on_status:\n    todo: [\"touch $OYEZ_VAULT/default-ran\"]\n")
        .unwrap();
    let todo = prepare(&vault, &machine(&dir), &run("todo", config));
    assert!(todo.run_hook(0).iter().all(|ran| ran.outcome == Outcome::Ok));
    assert!(vault.join("default-ran").exists());
    // Unreadable defaults: said, and the board's own still run.
    fs::write(dir.0.join("hooks.yml"), "hooks: [").unwrap();
    let said = prepare(&vault, &machine(&dir), &run("doing", config));
    assert!(said.trouble.is_some_and(|why| why.words.contains("default hooks")) && said.hooks.len() == 1);
}

#[test]
fn a_hook_run_is_handed_what_is_its_own_alone() {
    use oyez_core::hooks::prepare;
    let dir = TempDir::new();
    let vault = dir.0.join("vault");
    fs::create_dir_all(&vault).unwrap();
    // What runs hooks may itself be in a pane (`oyez task move`, `cargo run` in oyez): its pane's
    // secret and number are never a hook's.
    // SAFETY: std's `set_var` and `Command::spawn` take the same lock, and nothing in this test
    // binary reads the environment from C.
    unsafe {
        std::env::set_var("OYEZ_SECRET", "the-pane-s");
        std::env::set_var("OYEZ_PANE", "7");
    }
    let config = "columns: [todo, done]\nhooks:\n  on_status:\n    done: [\"echo \\\"[$OYEZ_SECRET|$OYEZ_PANE]\\\" >> $OYEZ_VAULT/said\"]\n";
    let done = prepare(&vault, &machine(&dir), &run("done", config));
    let handed = [("OYEZ_SECRET".to_string(), "its-own".to_string())];
    assert!(done.run_hook_with(0, &handed, None).iter().all(|ran| ran.outcome == Outcome::Ok));
    assert!(done.run_hook(0).iter().all(|ran| ran.outcome == Outcome::Ok));
    assert_eq!(fs::read_to_string(vault.join("said")).unwrap(), "[its-own|]\n[|]\n", "the next run is not handed it");
}

#[test]
fn a_watched_hook_is_written_as_its_pane_shows_it_headed_and_ended() {
    use oyez_core::histories::plain;
    use oyez_core::hooks::prepare;
    use std::sync::{Arc, Mutex};
    let dir = TempDir::new();
    let vault = dir.0.join("vault");
    fs::create_dir_all(&vault).unwrap();
    let config = "columns: [todo, done]\nhooks:\n  on_status:\n    done:\n      - name: check\n        cmd: echo checked\n      - name: push\n        cmd: echo refused >&2; exit 1\n";
    let done = prepare(&vault, &machine(&dir), &run("done", config));
    let seen = Arc::new(Mutex::new(Vec::<u8>::new()));
    let out = {
        let seen = seen.clone();
        Arc::new(move |bytes: &[u8]| seen.lock().unwrap().extend_from_slice(bytes))
    };
    let watch = Watch { columns: 80, out };
    assert!(done.run_hook_with(0, &[], Some(&watch)).iter().all(|ran| ran.outcome == Outcome::Ok));
    assert_eq!(done.run_hook_with(1, &[], Some(&watch))[0].outcome, Outcome::Failed(Some(1)));
    let shown = plain(&String::from_utf8(seen.lock().unwrap().clone()).unwrap());
    // Each end without its time, which varies.
    fn untimed(line: &str) -> &str {
        match line.starts_with("\u{258d} \u{2713}") || line.starts_with("\u{258d} \u{d7}") {
            true => line.rsplit_once(" \u{b7} ").map_or(line, |(said, _)| said),
            false => line,
        }
    }
    let ends: Vec<&str> = shown.lines().map(untimed).collect();
    assert_eq!(
        ends,
        [
            "\u{258d} 1 of 2 \u{b7} check",
            "\u{258d} echo checked",
            "checked",
            "\u{258d} \u{2713} check",
            "",
            "\u{258d} 2 of 2 \u{b7} push",
            "\u{258d} echo refused >&2; exit 1",
            "refused",
            "\u{258d} \u{d7} push failed \u{b7} exit 1",
        ],
        "{shown}"
    );
}

#[test]
fn a_hook_with_no_shell_to_run_in_never_passes() {
    use oyez_core::hooks::prepare;
    let dir = TempDir::new();
    let vault = dir.0.join("vault");
    fs::create_dir_all(&vault).unwrap();
    let mut machine = machine(&dir);
    machine.hooks_shell = Vec::new();
    let config = "columns: [todo, done]\nhooks:\n  on_status:\n    done: [\"true\"]\n";
    let done = prepare(&vault, &machine, &run("done", config));
    let ran = done.run_hook(0);
    assert!(
        matches!(ran.as_slice(), [only] if matches!(only.outcome, Outcome::NotStarted(_))),
        "it could not start, never ok: {ran:?}"
    );
}

#[test]
fn hooks_trusted_in_a_file_garbled_are_asked_about_again_and_trusting_starts_it_fresh() {
    let dir = TempDir::new();
    let file = oyez_core::state::prepare(&dir.0, std::path::Path::new("hooks-trusted.json")).unwrap();
    std::fs::write(&file, "{ not json").unwrap();
    let hook = oyez_core::hook_trust::Trusted { board: "b".into(), column: "done".into(), cmd: "cargo test".into() };
    oyez_core::hook_trust::trust(&dir.0, &hook).expect("trusted, the garbled file started fresh");
    assert!(oyez_core::hook_trust::load(&dir.0).unwrap().trusts("b", "done", "cargo test"));
}

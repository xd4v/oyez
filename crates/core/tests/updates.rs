//! oyez updating itself through Homebrew (`core::updates::upgrade`), against a `brew` of the
//! test's own: never the real one; and restarting once it is gone (`core::updates::when_gone`).

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;

use common::TempDir;
use oyez_core::updates::{upgrade, when_gone};

/// A shell whose `PATH` holds only a `brew` that runs `script`, and the system's tools.
fn shell_with_brew(dir: &TempDir, script: &str) -> Vec<String> {
    let bin = dir.0.join("bin");
    fs::create_dir_all(&bin).unwrap();
    let brew = bin.join("brew");
    fs::write(&brew, format!("#!/bin/sh\n{script}\n")).unwrap();
    fs::set_permissions(&brew, fs::Permissions::from_mode(0o755)).unwrap();
    let path = format!("PATH={}:/usr/bin:/bin", bin.display());
    ["/usr/bin/env", &path, "/bin/sh", "-c"].map(String::from).to_vec()
}

#[test]
fn homebrew_upgrades_oyez_with_its_tap_refreshed_and_nothing_asked() {
    let dir = TempDir::new();
    let said = dir.0.join("said");
    let script = format!(
        "echo \"$@ refresh=$HOMEBREW_AUTO_UPDATE_SECS\" > {}; read answer && echo \"asked: $answer\" >> {}; exit 0",
        said.display(),
        said.display()
    );
    assert_eq!(upgrade(&shell_with_brew(&dir, &script), "brew upgrade --cask oyez"), Ok(()));
    assert_eq!(fs::read_to_string(&said).unwrap(), "upgrade --cask oyez refresh=0\n", "and nothing to read");
}

#[test]
fn homebrew_runs_the_command_it_is_given_at_its_own_path() {
    let dir = TempDir::new();
    let said = dir.0.join("said");
    let shell = shell_with_brew(&dir, "exit 1");
    let brew = dir.file("prefix/bin/brew", &format!("#!/bin/sh\necho \"$@\" > {}\n", said.display()));
    fs::set_permissions(&brew, fs::Permissions::from_mode(0o755)).unwrap();
    let command = format!("{} install --cask --force oyez-sh/tap/oyez", brew.display());
    assert_eq!(upgrade(&shell, &command), Ok(()), "not the brew first on PATH");
    assert_eq!(fs::read_to_string(&said).unwrap(), "install --cask --force oyez-sh/tap/oyez\n");
}

#[test]
fn homebrew_failing_says_its_last_line() {
    let dir = TempDir::new();
    let script = "echo '==> Upgrading oyez'; echo \"Error: Download failed on Cask 'oyez'\" >&2; exit 1";
    let said = oyez_core::words::Trouble::read(
        &upgrade(&shell_with_brew(&dir, script), "brew upgrade --cask oyez").unwrap_err(),
    );
    assert_eq!(said.words, "oyez could not update itself: Homebrew said no.");
    assert!(
        said.output.is_some_and(|printed| printed.contains("Error: Download failed on Cask 'oyez'")),
        "behind copy output"
    );
}

#[test]
fn no_shell_to_run_homebrew_in_is_said() {
    assert!(upgrade(&[], "brew upgrade --cask oyez").is_err_and(|why| why.starts_with("oyez could not update itself")));
    let missing = ["/no/such/shell", "-c"].map(String::from);
    assert!(
        upgrade(&missing, "brew upgrade --cask oyez")
            .is_err_and(|why| why.starts_with("oyez could not update itself: shell would not start"))
    );
}

#[test]
fn what_runs_once_the_app_is_gone_waits_for_its_pipe_to_close() {
    let dir = TempDir::new();
    let ran = dir.0.join("ran");
    let ran_path = ran.display().to_string();
    let mut waiting = when_gone(&["/bin/sh", "-c", "echo ran > \"$0\"", &ran_path]).unwrap();
    let pipe = waiting.stdin.take().expect("the pipe the app holds");
    std::thread::sleep(std::time::Duration::from_millis(200));
    assert!(!ran.exists(), "not while the app holds its end");
    drop(pipe);
    assert!(waiting.wait().unwrap().success());
    assert_eq!(fs::read_to_string(&ran).unwrap(), "ran\n", "once it closed, as at the app's exit");
}

//! oyez updating itself through Homebrew (`core::updates::upgrade`), against a `brew` of the
//! test's own: never the real one.

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;

use common::TempDir;
use oyez_core::updates::upgrade;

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
    assert_eq!(upgrade(&shell_with_brew(&dir, &script)), Ok(()));
    assert_eq!(fs::read_to_string(&said).unwrap(), "upgrade --cask oyez refresh=0\n", "and nothing to read");
}

#[test]
fn homebrew_failing_says_its_last_line() {
    let dir = TempDir::new();
    let script = "echo '==> Upgrading oyez'; echo \"Error: Download failed on Cask 'oyez'\" >&2; exit 1";
    assert_eq!(
        upgrade(&shell_with_brew(&dir, script)),
        Err("oyez could not update: Error: Download failed on Cask 'oyez'".to_string())
    );
}

#[test]
fn no_shell_to_run_homebrew_in_is_said() {
    assert!(upgrade(&[]).is_err_and(|why| why.starts_with("oyez could not update")));
    let missing = ["/no/such/shell", "-c"].map(String::from);
    assert!(upgrade(&missing).is_err_and(|why| why.starts_with("oyez could not update: cannot run /no/such/shell")));
}

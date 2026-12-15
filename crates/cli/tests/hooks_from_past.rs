//! An agent connected by an older oyez keeps the hooks that oyez wrote into its config until it is
//! connected again, and they run today's `oyez` (the app's, updated under them). Each command every
//! release wrote (`crates/core/tests/from/<version>/home/`, `docs/RELEASING.md`) must still be one
//! today's `oyez` takes without a word.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use oyez_core::json::Json;

/// Where releases' `oyez` was, which the hooks name.
const RELEASED_OYEZ: &str = "/Applications/oyez.app/Contents/MacOS/oyez";

/// Every agent config with hooks each release wrote: Claude Code's and Codex's.
fn configs() -> Vec<PathBuf> {
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("../core/tests/from");
    let mut found = Vec::new();
    for release in std::fs::read_dir(&from).unwrap_or_else(|e| panic!("{}: {e}", from.display())).flatten() {
        for config in [".claude/settings.json", ".codex/hooks.json"] {
            let path = release.path().join("home").join(config);
            if path.is_file() {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

/// Each `"command"` in a config's hooks.
fn commands(json: &Json, found: &mut Vec<String>) {
    match json {
        Json::Object(fields) => {
            for (key, value) in fields {
                match (key.as_str(), value.as_str()) {
                    ("command", Some(command)) => found.push(command.to_string()),
                    _ => commands(value, found),
                }
            }
        }
        Json::Array(values) => values.iter().for_each(|value| commands(value, found)),
        _ => {}
    }
}

#[test]
fn every_hook_a_release_wrote_is_one_today_s_oyez_takes() {
    let configs = configs();
    assert!(configs.len() >= 2, "0.1.0's Claude Code and Codex configs at least: {configs:?}");
    let oyez = env!("CARGO_BIN_EXE_oyez");
    for config in configs {
        let text = std::fs::read_to_string(&config).unwrap();
        let mut found = Vec::new();
        commands(&Json::parse(&text).unwrap(), &mut found);
        assert!(!found.is_empty(), "{}: no hooks", config.display());
        for command in found {
            let today = command.replace(RELEASED_OYEZ, &format!("'{oyez}'"));
            assert_ne!(today, command, "{}: a hook not of oyez's: {command}", config.display());
            // Outside a pane, as a hook run anywhere else: its words are read, nothing is sent.
            let out = Command::new("/bin/sh")
                .args(["-c", &today])
                .env_remove("TASK_ID")
                .env_remove("OYEZ_PANE")
                .stdin(Stdio::null())
                .output()
                .unwrap();
            let said = String::from_utf8_lossy(&out.stderr);
            assert!(out.status.success() && said.is_empty(), "{}: `{command}` said {said}", config.display());
        }
    }
}

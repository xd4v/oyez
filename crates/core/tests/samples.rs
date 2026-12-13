//! What each release wrote, read by today's code (`docs/RELEASING.md`, Upgrades): a user may
//! update from any release to this one, so every release's samples must still read as written.

mod common;

use std::path::{Path, PathBuf};

use common::TempDir;
use oyez_core::samples;

#[test]
fn what_this_version_writes_reads_back_as_the_samples() {
    let dir = TempDir::new();
    samples::write(&dir.0).unwrap();
    assert_eq!(samples::read(&dir.0), Ok(samples::expected()));
}

#[test]
fn the_samples_leave_no_git_and_nothing_git_would_ignore() {
    let dir = TempDir::new();
    samples::write(&dir.0).unwrap();
    assert!(!dir.0.join("vault/.git").exists(), "a repo inside oyez's own");
    assert!(!dir.0.join("vault/.oyez/.gitignore").exists(), "it would keep the state out of the commit");
}

/// Every release's folder: `tests/from/<version>/`.
fn releases() -> Vec<(String, PathBuf)> {
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/from");
    let mut found: Vec<_> = std::fs::read_dir(&from)
        .unwrap_or_else(|e| panic!("{}: {e}", from.display()))
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .map(|entry| (entry.file_name().to_string_lossy().into_owned(), entry.path()))
        .collect();
    found.sort();
    found
}

#[test]
fn every_release_reads_as_it_wrote() {
    let releases = releases();
    assert!(releases.iter().any(|(version, _)| version == "0.1.0"), "{releases:?}");
    for (version, dir) in releases {
        assert_eq!(samples::read(&dir), Ok(samples::expected_from(&version)), "what {version} wrote");
    }
}

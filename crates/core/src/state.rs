//! The vault's folder of derived, per-machine state (decisions.md §3): saved spaces, window
//! locations, the files you viewed in a task's diff. Never synced, and ignoring itself in git
//! whatever the vault's own `.gitignore` says. Its files are versioned JSON and share one error.

use std::path::{Path, PathBuf};
use std::{fmt, fs, io};

use crate::json::JsonError;
use crate::task::TaskId;

pub const STATE_DIR: &str = ".oyez";

/// `<vault>/.oyez/<relative>`, its folders created, and `.oyez/.gitignore` written once
/// (never rewritten, so a hand edit stays).
pub fn prepare(vault: &Path, relative: &Path) -> io::Result<PathBuf> {
    let path = vault.join(STATE_DIR).join(relative);
    fs::create_dir_all(path.parent().expect("a state file is in a folder"))?;
    match crate::fs::write_new(&vault.join(STATE_DIR).join(".gitignore"), b"*\n") {
        Err(e) if e.kind() != io::ErrorKind::AlreadyExists => Err(e),
        _ => Ok(path),
    }
}

/// Refuses while the vault's git holds its state (`sync::holds_state`): whoever committed it chose
/// what it trusts and what its spaces type, so none of it is taken, nor written to. What git cannot
/// say refuses too. Asked where state is acted on (trust, a space reopened), never per frame.
pub fn not_in_git(vault: &Path) -> Result<(), StateFileError> {
    match crate::sync::holds_state(vault) {
        Ok(None) => Ok(()),
        Ok(Some(folder)) => Err(StateFileError::InGit(say!(
            "the vault has {folder}/ in git, which holds each Mac's own settings, so none of it is used: \
             remove it with git rm -rf {folder}, then commit, in the vault"
        ))),
        Err(why) => {
            Err(StateFileError::Invalid(say!("git could not say whether the vault has {STATE_DIR}/ in it ({why})")))
        }
    }
}

/// The task files in `.oyez/<folder>/`, by task: `<task>.json`, a name on several boards in
/// its board's folder (`infra/README.json`). What names no task is left out.
pub fn task_files(vault: &Path, folder: &str) -> Vec<(TaskId, PathBuf)> {
    let Ok(entries) = fs::read_dir(vault.join(STATE_DIR).join(folder)) else { return Vec::new() };
    let name = |path: &Path| path.file_stem().map(|stem| stem.to_string_lossy().into_owned());
    let mut files: Vec<(PathBuf, String)> = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        // The listing says what each entry is: no look at a file to learn it is one.
        match entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            true => {
                let board = entry.file_name().to_string_lossy().into_owned();
                let inner = fs::read_dir(&path).into_iter().flatten().flatten().map(|file| file.path());
                files.extend(inner.filter_map(|file| Some((file.clone(), format!("{board}/{}", name(&file)?)))));
            }
            false => files.extend(name(&path).map(|name| (path, name))),
        }
    }
    files.into_iter().filter_map(|(path, name)| Some((TaskId::parse(&name).ok()?, path))).collect()
}

/// A state file that could not be read or written.
#[derive(Debug)]
pub enum StateFileError {
    Io(io::Error),
    Json(JsonError),
    /// Written by a newer oyez: left as it is.
    Newer(i64),
    Invalid(String),
    /// Refused while the vault's git holds oyez's state (`not_in_git`): never taken for garbled,
    /// so never started fresh and written over.
    InGit(String),
}

/// Why, in plain words, after a message's colon.
impl fmt::Display for StateFileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StateFileError::Io(e) => f.write_str(&crate::words::disk(e)),
            StateFileError::Json(e) => f.write_str(&say!("it is garbled ({e})")),
            StateFileError::Newer(_) => f.write_str(&say!("a newer oyez wrote it: update this one")),
            StateFileError::Invalid(why) | StateFileError::InGit(why) => f.write_str(why),
        }
    }
}

impl std::error::Error for StateFileError {}

/// What a read of one of oyez's own files leaves to build on: a file garbled (not JSON, or not
/// one oyez wrote) is as none, so the next write starts it fresh; one a newer oyez wrote, or one
/// the disk would not give, stays an error, never written over.
pub fn fresh_if_garbled<T: Default>(read: Result<T, StateFileError>) -> Result<T, StateFileError> {
    match read {
        Err(StateFileError::Json(_) | StateFileError::Invalid(_)) => Ok(T::default()),
        read => read,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_of_oyez_s_own_that_is_garbled_starts_fresh_and_a_newer_one_is_kept() {
        let garbled = crate::json::Json::parse("{ not json").map(|_| 0).map_err(StateFileError::Json);
        assert_eq!(fresh_if_garbled(garbled).ok(), Some(0));
        let foreign: Result<i32, _> = Err(StateFileError::Invalid("no schema version".into()));
        assert_eq!(fresh_if_garbled(foreign).ok(), Some(0));
        let newer: Result<i32, _> = Err(StateFileError::Newer(9));
        assert!(matches!(fresh_if_garbled(newer), Err(StateFileError::Newer(9))), "a newer oyez's: never written over");
        let unread: Result<i32, _> = Err(StateFileError::Io(io::Error::from(io::ErrorKind::PermissionDenied)));
        assert!(matches!(fresh_if_garbled(unread), Err(StateFileError::Io(_))), "the disk's no: said");
    }
}

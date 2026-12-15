//! What a task's shell panes showed, kept on this Mac when oyez quits so they come back with it
//! (decisions.md §6 Space). Never in the vault, so never in git: a terminal shows secrets. Under
//! oyez's folder, readable only by you, a folder per task keyed by its vault's path.

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::earlier::Kept;
use crate::task::TaskId;

/// The most read back of one pane: its history's bound, with room.
pub const MAX_BYTES: u64 = 17 * 1024 * 1024;

/// Where a task's panes' histories are kept: `<support>/histories/<vault key>/<task>/`.
pub fn dir(support: &Path, vault: &Path, task: &TaskId) -> PathBuf {
    vault_dir(support, vault).join(task.to_string())
}

/// Where the vault at `vault` keeps its tasks' histories.
pub(crate) fn vault_dir(support: &Path, vault: &Path) -> PathBuf {
    // FNV-1a over the vault's path: a short name the same each launch, the path never spelt out.
    let key =
        vault.as_os_str().as_encoded_bytes().iter().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3)
        });
    support.join("histories").join(format!("{key:016x}"))
}

/// Keeps `panes` (their numbers and histories) as the task's, and only them: a pane closed since,
/// or that kept nothing, leaves no file. Each written aside then moved into place. What else the
/// task keeps here (its run of hooks, `hook_run::keep`, what panes drew over) is left as it is.
pub fn keep(dir: &Path, panes: &[(u64, Vec<u8>)]) -> io::Result<()> {
    let files = panes.iter().map(|(pane, history)| (pane.to_string(), history.clone())).collect();
    keep_files(dir, files, |name| name.parse::<u64>().is_ok())
}

/// Keeps what `panes` drew over (`core::earlier`) beside their histories, as `keep` keeps those:
/// a file each, `<pane>.earlier`, only for the panes given that kept something.
pub fn keep_earlier(dir: &Path, panes: &[(u64, Vec<Kept>)]) -> io::Result<()> {
    let files = panes
        .iter()
        .map(|(pane, lines)| (format!("{pane}{EARLIER}"), crate::earlier::written(lines).into_bytes()))
        .collect();
    keep_files(dir, files, |name| name.strip_suffix(EARLIER).is_some_and(|pane| pane.parse::<u64>().is_ok()))
}

/// What each pane drew over, as `keep_earlier` kept it.
pub fn load_earlier(dir: &Path) -> HashMap<u64, Vec<Kept>> {
    load_earlier_where(dir, |_| true)
}

/// As `load_earlier`, only the panes `wanted` says.
pub fn load_earlier_where(dir: &Path, wanted: impl Fn(u64) -> bool) -> HashMap<u64, Vec<Kept>> {
    let mut found = HashMap::new();
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = entry.file_name();
        let Some(pane) = name.to_str().and_then(|name| name.strip_suffix(EARLIER)?.parse::<u64>().ok()) else {
            continue;
        };
        if wanted(pane)
            && entry.metadata().is_ok_and(|metadata| metadata.len() <= MAX_BYTES)
            && let Ok(text) = std::fs::read_to_string(entry.path())
        {
            found.insert(pane, crate::earlier::read(&text));
        }
    }
    found
}

/// The name a pane's lines drawn over are kept under, after its number.
const EARLIER: &str = ".earlier";

/// Writes `files` (name, bytes) into `dir`, those empty left out, and removes the files `ours`
/// says are of the same kind that are not among them; the folder goes once nothing is left in it.
fn keep_files(dir: &Path, files: Vec<(String, Vec<u8>)>, ours: impl Fn(&str) -> bool) -> io::Result<()> {
    let kept: Vec<(String, Vec<u8>)> = files.into_iter().filter(|(_, bytes)| !bytes.is_empty()).collect();
    if !kept.is_empty() {
        make_dir(dir)?;
    }
    for (name, bytes) in &kept {
        write_only_yours(&dir.join(name), bytes)?;
    }
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        if ours(name.trim_end_matches(".part")) && !kept.iter().any(|(kept, _)| kept == name) {
            std::fs::remove_file(entry.path())?;
        }
    }
    // Nothing left: no folder.
    if kept.is_empty() && std::fs::read_dir(dir)?.next().is_none() {
        std::fs::remove_dir(dir)?;
    }
    Ok(())
}

/// The task's folder here, readable only by you.
pub(crate) fn make_dir(dir: &Path) -> io::Result<()> {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))
}

/// `bytes` written to `path`, readable only by you: written aside, then moved into place.
pub(crate) fn write_only_yours(path: &Path, bytes: &[u8]) -> io::Result<()> {
    use std::os::unix::fs::OpenOptionsExt;
    let mut aside = path.as_os_str().to_owned();
    aside.push(".part");
    let mut file = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&aside)?;
    io::Write::write_all(&mut file, bytes)?;
    std::fs::rename(&aside, path)
}

/// The task's kept histories by pane, with when each was kept; none when nothing is kept.
pub fn load(dir: &Path) -> HashMap<u64, (Vec<u8>, SystemTime)> {
    load_where(dir, |_| true)
}

/// What each pane kept, unread: its pane, the size of its history and of what it drew over
/// together, and when it was kept.
pub fn listed(dir: &Path) -> Vec<(u64, u64, SystemTime)> {
    let mut found: HashMap<u64, (u64, SystemTime)> = HashMap::new();
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        let Some(pane) = name.strip_suffix(EARLIER).unwrap_or(name).parse::<u64>().ok() else { continue };
        if let Ok(metadata) = entry.metadata()
            && let Ok(kept) = metadata.modified()
        {
            let (size, at) = found.entry(pane).or_insert((0, kept));
            *size += metadata.len();
            *at = (*at).max(kept);
        }
    }
    found.into_iter().map(|(pane, (size, at))| (pane, size, at)).collect()
}

/// As `load`, only the panes `wanted` says.
pub fn load_where(dir: &Path, wanted: impl Fn(u64) -> bool) -> HashMap<u64, (Vec<u8>, SystemTime)> {
    let mut found = HashMap::new();
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let Some(pane) = entry.file_name().to_str().and_then(|name| name.parse::<u64>().ok()) else { continue };
        if !wanted(pane) {
            continue;
        }
        let Ok(metadata) = entry.metadata() else { continue };
        if metadata.len() > MAX_BYTES {
            continue;
        }
        if let (Ok(history), Ok(kept)) = (std::fs::read(entry.path()), metadata.modified()) {
            found.insert(pane, (history, kept));
        }
    }
    found
}

/// A kept history as lines of text, its colours and styles taken out: what search reads of a pane
/// whose space is closed.
pub fn text(history: &[u8]) -> Vec<String> {
    if history.is_empty() {
        return Vec::new();
    }
    plain(&String::from_utf8_lossy(history)).split('\n').map(String::from).collect()
}

/// What a terminal's output says as text: its escapes (colours, titles, the cursor's moves) left
/// out, a line written over after a carriage return (a progress bar) only as it was left.
pub fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    // Where the line being written starts in `out`: a carriage return writes over it.
    let mut line = 0;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\x1b' => match chars.next() {
                // A control sequence: its parameters, up to its final byte.
                Some('[') => while chars.next().is_some_and(|c| !('\x40'..='\x7e').contains(&c)) {},
                // A string (a title, a link, a folder): up to its bell or its string terminator.
                Some(']' | 'P' | '_' | '^') => {
                    while let Some(c) = chars.next() {
                        if c == '\x07' || (c == '\x1b' && chars.next_if_eq(&'\\').is_some()) {
                            break;
                        }
                    }
                }
                // A character set chosen: its one byte more.
                Some('(' | ')' | '*' | '+') => {
                    chars.next();
                }
                _ => {}
            },
            '\r' if chars.peek() == Some(&'\n') => {}
            '\r' => out.truncate(line),
            '\n' => {
                out.push('\n');
                line = out.len();
            }
            c if c.is_control() && c != '\t' => {}
            c => out.push(c),
        }
    }
    out
}

/// Forgets every history kept for the vault at `vault`: a vault made there anew (the first run)
/// never shows what an old one's panes showed.
pub fn forget_vault(support: &Path, vault: &Path) -> io::Result<()> {
    match std::fs::remove_dir_all(vault_dir(support, vault)) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// Forgets the task's histories: the task is gone.
pub fn forget(dir: &Path) -> io::Result<()> {
    match std::fs::remove_dir_all(dir) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        done => done,
    }
}

/// What a pane starts with: its history, then a quiet line saying it was restored and when, the
/// program's first prompt below it.
pub fn restored(history: &[u8], age: Duration) -> Vec<u8> {
    if history.is_empty() {
        return Vec::new();
    }
    let mut bytes = history.to_vec();
    bytes.extend_from_slice(format!("\r\n\x1b[0;2mrestored \u{b7} {}\x1b[0m\r\n", crate::date::ago(age)).as_bytes());
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("oyez-histories-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn a_task_s_histories_are_under_oyez_s_folder_one_folder_per_vault_and_task() {
        let task = TaskId::parse("drag-cards").unwrap();
        let one = dir(Path::new("/s"), Path::new("/Users/me/vault"), &task);
        let other = dir(Path::new("/s"), Path::new("/Users/me/work-vault"), &task);
        assert!(one.starts_with("/s/histories") && one.ends_with("drag-cards"), "{one:?}");
        assert_ne!(one, other, "two vaults' tasks of the same name kept apart");
        assert_eq!(one, dir(Path::new("/s"), Path::new("/Users/me/vault"), &task), "the same each launch");
    }

    #[test]
    fn a_new_vault_where_one_was_starts_with_nothing_kept() {
        let root = temp("new-vault");
        let (vault, other) = (Path::new("/Users/me/oyez-try"), Path::new("/Users/me/vault"));
        let task = TaskId::parse("set-up-oyez").unwrap();
        keep(&dir(&root, vault, &task), &[(0, b"the old vault's pane".to_vec())]).unwrap();
        keep(&dir(&root, other, &task), &[(0, b"another vault's".to_vec())]).unwrap();
        forget_vault(&root, vault).unwrap();
        assert!(load(&dir(&root, vault, &task)).is_empty(), "made again at its path: none of the old one's");
        assert_eq!(load(&dir(&root, other, &task)).len(), 1, "other vaults keep theirs");
        forget_vault(&root, vault).expect("nothing kept: nothing to do");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn kept_histories_come_back_only_the_panes_kept_last_and_only_for_you() {
        let root = temp("keep");
        let task_dir = root.join("histories/v/t");
        keep(&task_dir, &[(0, b"zero".to_vec()), (3, b"three".to_vec())]).unwrap();
        let back = load(&task_dir);
        assert_eq!(back.len(), 2);
        assert_eq!(back[&3].0, b"three");
        let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&task_dir.join("3")), 0o600, "a file only you read");
        assert_eq!(mode(&task_dir), 0o700);
        keep(&task_dir, &[(3, b"three again".to_vec())]).unwrap();
        let back = load(&task_dir);
        assert_eq!(back.keys().collect::<Vec<_>>(), [&3], "pane 0 closed since: gone");
        assert_eq!(back[&3].0, b"three again");
        std::fs::write(task_dir.join("hooks"), "its run of hooks").unwrap();
        keep(&task_dir, &[]).unwrap();
        assert!(load(&task_dir).is_empty());
        assert!(task_dir.join("hooks").exists(), "what else the task keeps here stays");
        std::fs::remove_file(task_dir.join("hooks")).unwrap();
        keep(&task_dir, &[]).unwrap();
        assert!(!task_dir.exists(), "nothing left: no folder");
        keep(&task_dir, &[(1, b"one".to_vec())]).unwrap();
        forget(&task_dir).unwrap();
        assert!(!task_dir.exists(), "the task gone: its histories too");
        assert!(load(&root.join("never")).is_empty(), "nothing kept: nothing");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn what_panes_drew_over_is_kept_beside_their_histories_only_the_panes_kept_last() {
        use crate::earlier::{Kept, hash};
        let root = temp("earlier");
        let task_dir = root.join("histories/v/t");
        let line = |text: &str| Kept { hash: hash(text), text: text.into(), left: SystemTime::UNIX_EPOCH };
        keep(&task_dir, &[(0, b"zero".to_vec())]).unwrap();
        keep_earlier(&task_dir, &[(0, vec![line("why only on push?")]), (3, vec![line("three")])]).unwrap();
        let back = load_earlier(&task_dir);
        assert_eq!(back[&0], [line("why only on push?")]);
        assert_eq!(back[&3], [line("three")]);
        assert_eq!(std::fs::metadata(task_dir.join("3.earlier")).unwrap().permissions().mode() & 0o777, 0o600);
        assert_eq!(load(&task_dir).keys().collect::<Vec<_>>(), [&0], "a history and what a pane drew over apart");
        let mut sizes: Vec<(u64, u64)> = listed(&task_dir).into_iter().map(|(pane, size, _)| (pane, size)).collect();
        sizes.sort();
        let earlier = |text: &str| crate::earlier::written(&[line(text)]).len() as u64;
        assert_eq!(sizes, [(0, 4 + earlier("why only on push?")), (3, earlier("three"))], "what search's bound counts");
        keep_earlier(&task_dir, &[(3, vec![line("three again")]), (4, Vec::new())]).unwrap();
        let back = load_earlier(&task_dir);
        assert_eq!(back.keys().collect::<Vec<_>>(), [&3], "pane 0 closed since, pane 4 kept nothing");
        assert_eq!(load(&task_dir).len(), 1, "histories are keep's");
        keep(&task_dir, &[]).unwrap();
        keep_earlier(&task_dir, &[]).unwrap();
        assert!(!task_dir.exists(), "nothing left: no folder");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_terminal_s_output_reads_as_the_text_it_shows() {
        assert_eq!(plain("\x1b[1m\x1b[32mCompiling\x1b[0m oyez\r\n"), "Compiling oyez\n", "colours");
        assert_eq!(plain("Building [=> ] 1/3\rBuilding [==>] 3/3\r\ndone"), "Building [==>] 3/3\ndone", "a bar");
        assert_eq!(plain("\x1b]0;title\x07a\x1b]8;;https://x\x1b\\b\x1b]8;;\x1b\\"), "ab", "titles, links");
        assert_eq!(plain("\x1b(Ba\tb\x07\x1b[2K\x1b[1Gc"), "a\tbc", "a charset, a bell, a line cleared");
        assert_eq!(plain("one\ntwo\r"), "one\n", "a line left empty");
    }

    #[test]
    fn a_kept_history_reads_as_its_lines_without_their_colours() {
        let history =
            "\x1b[0;1;31mred\x1b[0m line\r\n\r\n\x1b[0;38;2;1;2;3mrgb\x1b[0m \u{e9}t\u{e9}\r\nlast".as_bytes();
        assert_eq!(text(history), ["red line", "", "rgb \u{e9}t\u{e9}", "last"]);
        assert!(text(b"").is_empty());
    }

    #[test]
    fn a_restored_pane_says_so_under_what_it_showed() {
        let bytes = restored(b"old output", Duration::from_secs(3 * 3600));
        assert_eq!(String::from_utf8(bytes).unwrap(), "old output\r\n\x1b[0;2mrestored \u{b7} 3h ago\x1b[0m\r\n");
        assert!(restored(b"", Duration::ZERO).is_empty(), "nothing kept: nothing said");
    }
}

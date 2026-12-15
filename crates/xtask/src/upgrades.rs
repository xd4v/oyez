//! `cargo xtask release --upgrades`: what only past releases themselves can check
//! (`docs/RELEASING.md`, Upgrades). Each one's `oyez` reads what this version writes and moves a
//! task in it, changing its `status:` line alone; and macOS keeps the permissions it gave them,
//! the app's designated requirement unchanged. Decided here from what `gh`, `codesign` and the
//! files say; `main.rs` runs them.

use oyez_core::json::Json;
use oyez_core::updates::Version;

/// The releases out, from `gh release list --json tagName,isDraft`: drafts and what is not a
/// version left out, newest first.
/// How a past release's `oyez install-release` answered, from its exit code and what it said:
/// `true`, the new DMG in place; `false`, a release older than the command (exit 2, its usage), so
/// not asked; `Err`, why it refused, which no copy of it out there could then install.
pub fn updater_answered(code: i32, said: &str) -> Result<bool, String> {
    match code {
        0 => Ok(true),
        2 if said.contains("unknown command") => Ok(false),
        _ => Err(said
            .lines()
            .map(str::trim)
            .rfind(|line| !line.is_empty())
            .unwrap_or("it failed, saying nothing")
            .into()),
    }
}

pub fn released(listed: &str) -> Result<Vec<Version>, String> {
    let listed = Json::parse(listed).map_err(|e| format!("gh release list: {e}"))?;
    let entries = listed.as_array().ok_or("gh release list: not a list")?;
    let mut versions: Vec<Version> = entries
        .iter()
        .filter(|entry| entry.get("isDraft") == Some(&Json::Bool(false)))
        .filter_map(|entry| Version::parse(entry.get("tagName")?.as_str()?.strip_prefix('v')?))
        .collect();
    versions.sort_by(|a, b| b.cmp(a));
    Ok(versions)
}

/// The designated requirement `codesign -d -r-` says of an app: what macOS keeps its permissions
/// by (TCC), so an update that changes it asks for each again.
pub fn requirement(said: &str) -> Option<String> {
    said.lines().find_map(|line| line.strip_prefix("designated => ")).map(|rule| rule.trim().to_string())
}

/// Whether a task file moved by an older `oyez` changed its `status:` line and nothing else.
pub fn only_its_status(before: &str, after: &str, status: &str) -> Result<(), String> {
    let (old, new): (Vec<&str>, Vec<&str>) = (before.lines().collect(), after.lines().collect());
    if old.len() != new.len() {
        let lost: Vec<&str> = old.iter().filter(|line| !new.contains(line)).copied().collect();
        let added: Vec<&str> = new.iter().filter(|line| !old.contains(line)).copied().collect();
        return Err(format!("the move lost {lost:?} and added {added:?}"));
    }
    let mut moved = false;
    for (was, now) in old.iter().zip(&new).filter(|(was, now)| was != now) {
        // A comment after it stays, as a surgical edit keeps it.
        let value = now.split(" #").next().unwrap_or_default().trim_end();
        match was.starts_with("status:") && value == format!("status: {status}") {
            true => moved = true,
            false => return Err(format!("the move changed `{was}` to `{now}`")),
        }
    }
    moved.then_some(()).ok_or_else(|| format!("the move left its status line as it was, not `status: {status}`"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_releases_out_are_their_tags_newest_first_drafts_left_out() {
        let listed = r#"[{"tagName":"v0.1.0","isDraft":false},{"tagName":"v0.3.0","isDraft":true},
            {"tagName":"v0.2.0","isDraft":false},{"tagName":"nightly","isDraft":false}]"#;
        let versions: Vec<String> = released(listed).unwrap().iter().map(Version::to_string).collect();
        assert_eq!(versions, ["0.2.0", "0.1.0"]);
        assert!(released("not json").is_err());
    }

    #[test]
    fn the_requirement_is_the_line_codesign_says_it_on() {
        let said = "Executable=/A/oyez.app/Contents/MacOS/oyez-app\n\
                    designated => identifier \"sh.oyez.app\" and anchor apple generic and certificate leaf[subject.OU] = \"ABCDE12345\"\n";
        assert_eq!(
            requirement(said).as_deref(),
            Some(
                "identifier \"sh.oyez.app\" and anchor apple generic and certificate leaf[subject.OU] = \"ABCDE12345\""
            )
        );
        assert_eq!(requirement("Executable=/A\n"), None, "unsigned: none");
    }

    #[test]
    fn a_move_by_an_older_oyez_changes_the_status_line_alone() {
        let before = "---\nstatus: review\nrepos: [a]\nnew_key: kept\n---\n\n# Drag\n";
        let moved = "---\nstatus: ongoing\nrepos: [a]\nnew_key: kept\n---\n\n# Drag\n";
        assert_eq!(only_its_status(before, moved, "ongoing"), Ok(()));
        let commented = |status: &str| format!("---\nstatus: {status}  # where it is\n---\n");
        assert_eq!(only_its_status(&commented("review"), &commented("ongoing"), "ongoing"), Ok(()));
        let lost = "---\nstatus: ongoing\nrepos: [a]\n---\n\n# Drag\n";
        assert!(only_its_status(before, lost, "ongoing").unwrap_err().contains("new_key: kept"));
        let unmoved = before;
        assert!(only_its_status(before, unmoved, "ongoing").unwrap_err().contains("status"));
        let rewritten = "---\nstatus: ongoing\nrepos: [ a ]\nnew_key: kept\n---\n\n# Drag\n";
        assert!(only_its_status(before, rewritten, "ongoing").unwrap_err().contains("repos: [ a ]"));
    }

    #[test]
    fn a_past_updater_installs_the_dmg_or_is_older_than_the_check_or_refuses_it() {
        assert_eq!(updater_answered(0, ""), Ok(true));
        let older = "oyez: unknown command `install-release` (see `oyez help`)\n";
        assert_eq!(updater_answered(2, older), Ok(false), "a release before its updater could be asked");
        let refused = "oyez could not update: the new oyez is not signed by its developer\n";
        assert_eq!(
            updater_answered(1, refused),
            Err("oyez could not update: the new oyez is not signed by its developer".to_string())
        );
        assert_eq!(updater_answered(1, ""), Err("it failed, saying nothing".to_string()));
    }
}

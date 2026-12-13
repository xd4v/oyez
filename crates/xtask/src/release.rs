//! `cargo xtask release`: oyez for every Mac (`docs/plans/signing-and-release.md`). One universal
//! binary each for the app and `oyez`, the bundle signed with the Developer ID and the hardened
//! runtime, notarized by Apple and stapled, then a DMG signed, notarized and stapled in its turn.
//! Apple's own tools do the work (`codesign`, `notarytool`, `stapler`, `hdiutil`, `lipo`); what
//! they say is read here.

use std::path::{Path, PathBuf};
use std::process::Command;

use oyez_core::json::Json;

use crate::bundle::Signing;

/// The release's bundle identifier, from `oyez.sh`, for good: settings, permissions and the cask
/// all hang on it. The app's own, so the two never differ: only a release checks for updates.
pub const IDENTIFIER: &str = oyez_core::updates::RELEASE_IDENTIFIER;
/// Apple silicon and Intel, joined into one binary each.
pub const TARGETS: [&str; 2] = ["aarch64-apple-darwin", "x86_64-apple-darwin"];
/// What `xcrun notarytool store-credentials` saved the notarization key as, once.
pub const NOTARY_PROFILE: &str = "oyez";

/// A Developer ID identity in the keychain: its certificate's SHA-1, which `codesign` is given so
/// two certificates of the same name are never confused, and its name, to say.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Identity {
    pub sha1: String,
    pub name: String,
}

/// The one Developer ID Application identity in `found`, what
/// `security find-identity -v -p codesigning` says; none, or several, said as what to do.
pub fn developer_id(found: &str) -> Result<Identity, String> {
    // `  1) <SHA-1> "<name>"`, one a line.
    let identities: Vec<Identity> = found
        .lines()
        .filter_map(|line| {
            let (_, rest) = line.trim().split_once(") ")?;
            let (sha1, name) = rest.split_once(' ')?;
            let name = name.trim().strip_prefix('"')?.strip_suffix('"')?;
            name.starts_with("Developer ID Application: ")
                .then(|| Identity { sha1: sha1.to_string(), name: name.to_string() })
        })
        .collect();
    match identities.as_slice() {
        [one] => Ok(one.clone()),
        [] => Err("no Developer ID Application identity in the keychain: make it once, as \
                   docs/plans/signing-and-release.md says (David's part)"
            .into()),
        several => Err(format!(
            "{} Developer ID Application identities in the keychain, so none is picked: {}. Keep the \
             one to sign with, and delete the other from Keychain Access (its .p12 backup stays)",
            several.len(),
            several.iter().map(|identity| identity.name.as_str()).collect::<Vec<_>>().join(", ")
        )),
    }
}

/// Whether `version` can ship: `major.minor.patch`, and not the workspace's unreleased `0.0.0`.
pub fn shippable(version: &str) -> Result<(), String> {
    let parts: Vec<&str> = version.split('.').collect();
    let numbers =
        parts.len() == 3 && parts.iter().all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()));
    if !numbers {
        return Err(format!("version {version} is not major.minor.patch"));
    }
    if parts.iter().all(|part| part.bytes().all(|b| b == b'0')) {
        return Err("version 0.0.0 is the unreleased one: set the release's in the workspace's Cargo.toml".into());
    }
    Ok(())
}

/// What notarization said of a submission it did not accept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
    pub id: Option<String>,
    pub status: String,
}

/// Apple's verdict, from `notarytool submit --wait --output-format json`: the submission's id
/// when it was accepted.
pub fn accepted(said: &str) -> Result<String, Refused> {
    let Ok(json) = Json::parse(said.trim()) else {
        return Err(Refused { id: None, status: said.trim().to_string() });
    };
    let id = json.get("id").and_then(Json::as_str).map(str::to_string);
    let status = json.get("status").and_then(Json::as_str).unwrap_or("no status").to_string();
    match (status.as_str(), id) {
        ("Accepted", Some(id)) => Ok(id),
        (_, id) => Err(Refused { id, status }),
    }
}

/// Where releases are published: the DMG on GitHub Releases, the cask in the tap.
pub const REPO: &str = "xd4v/oyez";
pub const TAP: &str = "oyez-sh/homebrew-tap";

/// The DMG's file name, the same for every version (the version is in the release's tag), so
/// `releases/latest/download/oyez.dmg` always serves the newest.
pub const DMG: &str = "oyez.dmg";

/// A version's entry in `CHANGELOG.md`: its headline (the first line under its heading, what the
/// what's-new banner says) and the rest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub headline: String,
    pub body: String,
}

/// The top entry of `changelog`, which must be `version`'s, with a headline.
pub fn changelog_entry(changelog: &str, version: &str) -> Result<Entry, String> {
    // `## <version> · <date>`, its headline on the next line, then the rest up to the next entry.
    let mut lines = changelog.lines().skip_while(|line| !line.starts_with("## "));
    let heading = lines.next().ok_or_else(|| {
        format!("CHANGELOG.md has no entry: it opens with `## {version}`, its headline on the next line")
    })?;
    let top = heading.trim_start_matches("## ").split_whitespace().next().unwrap_or("");
    if top != version {
        return Err(format!("CHANGELOG.md opens with {top}, not {version}: write {version}'s entry first"));
    }
    let headline = lines.next().unwrap_or("").trim();
    if headline.is_empty() || headline.starts_with(['-', '*', '#']) {
        return Err(format!(
            "CHANGELOG.md's {version} has no headline: one line under its heading, a change a user would feel"
        ));
    }
    let body: Vec<&str> = lines.take_while(|line| !line.starts_with("## ")).collect();
    Ok(Entry { headline: headline.to_string(), body: body.join("\n").trim().to_string() })
}

/// Whether this checkout can be published: nothing uncommitted (`git status --porcelain`), and
/// the commit built is `main`'s as GitHub has it, so every DMG traces to its source.
pub fn publishable(status: &str, head: &str, origin_main: &str) -> Result<(), String> {
    if !status.trim().is_empty() {
        return Err("there are uncommitted changes: a release is built from a commit, whole".into());
    }
    if head != origin_main {
        return Err(format!("{head} is not main as GitHub has it ({origin_main}): release from main, pushed"));
    }
    Ok(())
}

/// The GitHub Release's notes: the entry, then the commit it was built from and the DMG's SHA-256.
pub fn notes(entry: &Entry, commit: &str, sha256: &str) -> String {
    let mut notes = entry.headline.clone();
    if !entry.body.is_empty() {
        notes.push_str(&format!("\n\n{}", entry.body));
    }
    notes.push_str(&format!("\n\nBuilt from {commit}. `{DMG}` SHA-256: `{sha256}`\n"));
    notes
}

/// The tap's `Casks/oyez.rb` for `version`.
pub fn cask(version: &str, sha256: &str) -> String {
    // No `auto_updates`, so `brew outdated` and `brew upgrade` see oyez; no `uninstall quit:`,
    // which would quit oyez and every agent in it to upgrade (docs/plans/app-updates.md).
    format!(
        r##"cask "oyez" do
  version "{version}"
  sha256 "{sha256}"

  url "https://github.com/{REPO}/releases/download/v#{{version}}/{DMG}"
  name "oyez"
  desc "Native Mac workspace for running coding agents"
  homepage "https://oyez.sh/"

  depends_on macos: ">= :catalina"

  app "oyez.app"
  binary "#{{appdir}}/oyez.app/Contents/MacOS/oyez"

  zap trash: "~/Library/Application Support/oyez"
end
"##
    )
}

/// Joins `parts`, one binary per Mac, into one universal binary at `out`.
pub fn universal(parts: &[PathBuf], out: &Path) -> Result<(), String> {
    run(Command::new("lipo").arg("-create").args(parts).arg("-output").arg(out))
}

/// The DMG at `dmg`: the bundle `app` and a link to `/Applications` to drag it onto, compressed,
/// then signed as `signing` says. Made beside it and moved in, so a failure leaves none.
pub fn disk_image(app: &Path, dmg: &Path, signing: Signing) -> Result<(), String> {
    let (staging, part) = (dmg.with_extension("staging"), dmg.with_extension("part.dmg"));
    let _ = std::fs::remove_dir_all(&staging);
    let _ = std::fs::remove_file(&part);
    let made = stage(app, &staging).and_then(|()| {
        run(Command::new("hdiutil")
            .args(["create", "-quiet", "-volname", crate::bundle::NAME, "-fs", "HFS+", "-format", "ULFO", "-srcfolder"])
            .arg(&staging)
            .arg(&part))?;
        run(Command::new("codesign").args(signing.disk_image_args()).arg(&part))?;
        std::fs::rename(&part, dmg).map_err(|e| format!("{}: {e}", dmg.display()))
    });
    let _ = std::fs::remove_dir_all(&staging);
    if made.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    made
}

/// What the DMG shows: the bundle, its signature kept (`ditto`), and the link to `/Applications`.
fn stage(app: &Path, staging: &Path) -> Result<(), String> {
    let name = app.file_name().ok_or_else(|| format!("{} is no bundle", app.display()))?;
    std::fs::create_dir_all(staging).map_err(|e| format!("{}: {e}", staging.display()))?;
    run(Command::new("ditto").arg(app).arg(staging.join(name)))?;
    std::os::unix::fs::symlink("/Applications", staging.join("Applications"))
        .map_err(|e| format!("{}: {e}", staging.display()))
}

/// Whether notarization can be asked, before anything is built: the keychain profile answers.
pub fn notary_ready() -> Result<(), String> {
    let mut history = Command::new("xcrun");
    history.args(["notarytool", "history", "--keychain-profile", NOTARY_PROFILE]);
    said(&mut history).map(|_| ()).map_err(|why| {
        format!("notarization cannot be asked ({why}): save its key once as the profile `{NOTARY_PROFILE}`, as docs/plans/signing-and-release.md says (David's part)")
    })
}

/// Sends `path` to Apple's notary service and waits for its verdict: an app goes zipped (and the
/// zip goes after), a DMG as it is. A refusal is said with Apple's log of why.
pub fn notarize(path: &Path) -> Result<(), String> {
    let app = path.extension().is_some_and(|extension| extension == "app");
    let upload = if app { path.with_extension("zip") } else { path.to_path_buf() };
    if app {
        run(Command::new("ditto").args(["-c", "-k", "--keepParent"]).arg(path).arg(&upload))?;
    }
    let out = Command::new("xcrun")
        .args(["notarytool", "submit"])
        .arg(&upload)
        .args(["--keychain-profile", NOTARY_PROFILE, "--wait", "--output-format", "json"])
        .output();
    if app {
        let _ = std::fs::remove_file(&upload);
    }
    let out = out.map_err(|e| format!("xcrun notarytool: {e}"))?;
    // Its verdict is on stdout whatever its exit: a refusal exits non-zero too.
    match accepted(&String::from_utf8_lossy(&out.stdout)) {
        Ok(_) => Ok(()),
        Err(Refused { id: Some(id), status }) => {
            let mut log = Command::new("xcrun");
            log.args(["notarytool", "log", &id, "--keychain-profile", NOTARY_PROFILE]);
            let log = said(&mut log).unwrap_or_else(|why| why);
            Err(format!("notarization said {status} for {} (submission {id}):\n{}", path.display(), log.trim()))
        }
        Err(Refused { id: None, status }) => Err(format!(
            "notarization of {} failed: {} {}",
            path.display(),
            status,
            String::from_utf8_lossy(&out.stderr).trim()
        )),
    }
}

/// Staples Apple's ticket to `path`, so it opens offline too, and checks it holds.
pub fn staple(path: &Path) -> Result<(), String> {
    run(Command::new("xcrun").args(["stapler", "staple"]).arg(path))?;
    staple_holds(path)
}

/// Gatekeeper's own verdict, as on a Mac that downloads them: the app runs, the DMG opens.
pub fn assess(app: &Path, dmg: &Path) -> Result<(), String> {
    run(Command::new("spctl").args(["--assess", "--type", "execute"]).arg(app))?;
    assess_dmg(dmg)
}

/// Gatekeeper's verdict on a DMG alone.
pub fn assess_dmg(dmg: &Path) -> Result<(), String> {
    run(Command::new("spctl").args(["--assess", "--type", "open", "--context", "context:primary-signature"]).arg(dmg))
}

/// Whether `path` still carries its stapled ticket (a copy downloaded back, say).
pub fn staple_holds(path: &Path) -> Result<(), String> {
    run(Command::new("xcrun").args(["stapler", "validate"]).arg(path))
}

/// The SHA-256 of `path`, in hex, as the cask says it.
pub fn sha256(path: &Path) -> Result<String, String> {
    let said = said(Command::new("shasum").args(["-a", "256"]).arg(path))?;
    said.split_whitespace()
        .next()
        .map(str::to_string)
        .ok_or_else(|| format!("shasum said nothing of {}", path.display()))
}

/// Runs `command` to its end: what it printed when it failed, said with its program.
fn run(command: &mut Command) -> Result<(), String> {
    said(command).map(|_| ())
}

/// What `command` printed, or, when it failed, why, with its program.
fn said(command: &mut Command) -> Result<String, String> {
    let program = command.get_program().to_string_lossy().into_owned();
    let out = command.output().map_err(|e| format!("{program}: {e}"))?;
    let (stdout, stderr) = (String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    match out.status.success() {
        true => Ok(stdout.into_owned()),
        false => {
            Err(format!("{program} failed: {}", if stderr.trim().is_empty() { stdout.trim() } else { stderr.trim() }))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: &str = r#"  1) 0123456789ABCDEF0123456789ABCDEF01234567 "Developer ID Application: David Baussart (3HXXXXXXXX)"
     1 valid identities found
"#;

    #[test]
    fn the_developer_id_is_found_by_its_sha1() {
        let found =
            format!("  1) AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA \"Apple Development: David Baussart (XYZ)\"\n{ONE}");
        let identity = developer_id(&found).unwrap();
        assert_eq!(identity.sha1, "0123456789ABCDEF0123456789ABCDEF01234567");
        assert_eq!(identity.name, "Developer ID Application: David Baussart (3HXXXXXXXX)");
    }

    #[test]
    fn no_developer_id_says_where_to_make_one() {
        let why = developer_id("     0 valid identities found\n").unwrap_err();
        assert!(why.contains("no Developer ID Application"), "{why}");
        assert!(why.contains("signing-and-release.md"), "points to David's part: {why}");
    }

    #[test]
    fn two_developer_ids_are_named_never_one_picked() {
        let found = format!(
            "{ONE}  2) 89ABCDEF0123456789ABCDEF0123456789ABCDEF \"Developer ID Application: oyez SAS (3HXXXXXXXX)\"\n"
        );
        let why = developer_id(&found).unwrap_err();
        assert!(why.contains("David Baussart") && why.contains("oyez SAS"), "{why}");
    }

    #[test]
    fn only_a_released_version_ships() {
        assert_eq!(shippable("0.1.0"), Ok(()));
        assert_eq!(shippable("1.12.3"), Ok(()));
        assert!(shippable("0.0.0").unwrap_err().contains("Cargo.toml"), "says where to set it");
        assert!(shippable("0.1").is_err());
        assert!(shippable("0.1.0-beta").is_err());
    }

    #[test]
    fn an_accepted_submission_gives_its_id() {
        let said =
            r#"{"id":"2efe2717-52ef-43a5-96dc-0797e4ca1041","message":"Processing complete","status":"Accepted"}"#;
        assert_eq!(accepted(said), Ok("2efe2717-52ef-43a5-96dc-0797e4ca1041".to_string()));
    }

    #[test]
    fn a_refused_one_keeps_its_id_for_the_log() {
        let said = r#"{"id":"2efe2717","message":"Processing complete","status":"Invalid"}"#;
        assert_eq!(accepted(said), Err(Refused { id: Some("2efe2717".into()), status: "Invalid".into() }));
        let garbled = accepted("Error: HTTP status code: 401").unwrap_err();
        assert_eq!(garbled.id, None);
        assert!(garbled.status.contains("401"), "what it said is kept: {}", garbled.status);
    }

    const CHANGELOG: &str = "# Changelog\n\n## 0.2.0 · 2026-12-20\nReorder kanban boards\n\n- Drag a board in the sidebar.\n\n## 0.1.0 · 2026-12-13\nThe first oyez\n";

    #[test]
    fn the_top_entry_gives_the_headline_and_the_rest() {
        let entry = changelog_entry(CHANGELOG, "0.2.0").unwrap();
        assert_eq!(entry.headline, "Reorder kanban boards");
        assert_eq!(entry.body, "- Drag a board in the sidebar.");
    }

    #[test]
    fn a_version_the_changelog_does_not_open_with_is_refused() {
        let why = changelog_entry(CHANGELOG, "0.1.0").unwrap_err();
        assert!(why.contains("0.2.0") && why.contains("CHANGELOG.md"), "{why}");
        assert!(changelog_entry("# Changelog\n", "0.1.0").is_err(), "no entry at all");
        let headless = changelog_entry("## 0.1.0 · 2026-12-13\n\n- a change\n", "0.1.0").unwrap_err();
        assert!(headless.contains("headline"), "{headless}");
        let listed = changelog_entry("## 0.1.0\n- a change\n", "0.1.0").unwrap_err();
        assert!(listed.contains("headline"), "a list item is no headline: {listed}");
    }

    #[test]
    fn only_main_as_github_has_it_and_nothing_uncommitted_is_published() {
        assert_eq!(publishable("", "abc123", "abc123"), Ok(()));
        let dirty = publishable(" M crates/app/src/lib.rs\n", "abc123", "abc123").unwrap_err();
        assert!(dirty.contains("uncommitted"), "{dirty}");
        let elsewhere = publishable("", "abc123", "def456").unwrap_err();
        assert!(elsewhere.contains("main"), "{elsewhere}");
    }

    #[test]
    fn the_notes_say_what_changed_and_where_it_was_built_from() {
        let entry = Entry { headline: "Reorder kanban boards".into(), body: "- Drag a board.".into() };
        let notes = notes(&entry, "0123abcd", "c25c2f1a");
        assert!(notes.starts_with("Reorder kanban boards\n\n- Drag a board.\n"), "{notes}");
        assert!(notes.contains("Built from 0123abcd"), "{notes}");
        assert!(notes.contains("c25c2f1a"), "{notes}");
    }

    #[test]
    fn the_cask_installs_the_app_and_the_command_and_never_quits_it() {
        let cask = cask("0.2.0", "c25c2f1a");
        for line in [
            "cask \"oyez\" do",
            "  version \"0.2.0\"",
            "  sha256 \"c25c2f1a\"",
            "  url \"https://github.com/xd4v/oyez/releases/download/v#{version}/oyez.dmg\"",
            "  depends_on macos: \">= :catalina\"",
            "  app \"oyez.app\"",
            "  binary \"#{appdir}/oyez.app/Contents/MacOS/oyez\"",
        ] {
            assert!(cask.lines().any(|said| said == line), "{line} in:\n{cask}");
        }
        assert!(!cask.contains("auto_updates"), "brew outdated and brew upgrade see oyez");
        assert!(!cask.contains("quit"), "Homebrew never quits oyez and its agents");
    }
}

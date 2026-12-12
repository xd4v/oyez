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
/// all hang on it.
pub const IDENTIFIER: &str = "sh.oyez.app";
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

/// The DMG's file name.
pub fn dmg_name(version: &str) -> String {
    format!("oyez-{version}.dmg")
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
    run(Command::new("xcrun").args(["stapler", "validate"]).arg(path))
}

/// Gatekeeper's own verdict, as on a Mac that downloads them: the app runs, the DMG opens.
pub fn assess(app: &Path, dmg: &Path) -> Result<(), String> {
    run(Command::new("spctl").args(["--assess", "--type", "execute"]).arg(app))?;
    run(Command::new("spctl").args(["--assess", "--type", "open", "--context", "context:primary-signature"]).arg(dmg))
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

    #[test]
    fn the_dmg_is_named_by_its_version() {
        assert_eq!(dmg_name("0.1.0"), "oyez-0.1.0.dmg");
    }
}

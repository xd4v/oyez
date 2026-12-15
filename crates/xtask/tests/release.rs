//! A release's own steps on a real disk, by Apple's real `lipo`, `hdiutil` and `codesign`; signed
//! ad hoc here, as no test has the Developer ID.

use std::path::{Path, PathBuf};
use std::process::Command;

use xtask::bundle::{self, IDENTIFIER, Signing};
use xtask::release;

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("oyez-release-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn said(program: &str, args: &[&str]) -> String {
    let out = Command::new(program).args(args).output().unwrap();
    assert!(out.status.success(), "{program} {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn path(path: &Path) -> &str {
    path.to_str().unwrap()
}

#[test]
fn one_binary_per_mac_is_joined_into_one_for_both() {
    let dir = TempDir::new("universal");
    // `true` is universal already: taken apart, then joined again.
    let archs = said("lipo", &["-archs", "/usr/bin/true"]);
    let archs: Vec<&str> = archs.split_whitespace().collect();
    assert!(archs.len() >= 2, "{archs:?}");
    let parts: Vec<PathBuf> = archs
        .iter()
        .map(|arch| {
            let part = dir.0.join(format!("true-{arch}"));
            said("lipo", &["/usr/bin/true", "-thin", arch, "-output", path(&part)]);
            part
        })
        .collect();
    let joined = dir.0.join("true");
    release::universal(&parts, &joined).unwrap();
    assert_eq!(said("lipo", &["-archs", path(&joined)]).split_whitespace().collect::<Vec<_>>(), archs);
    assert!(release::universal(&[dir.0.join("gone")], &dir.0.join("none")).is_err(), "a failure is said");
}

#[test]
fn the_dmg_holds_the_app_and_a_way_to_applications_signed() {
    let dir = TempDir::new("dmg");
    let binary = |name: &str| {
        let path = dir.0.join(name);
        std::fs::copy("/usr/bin/true", &path).unwrap();
        path
    };
    let (main, oyez) = (binary("oyez-app"), binary("oyez"));
    let icon = dir.0.join("AppIcon.icns");
    std::fs::write(&icon, b"icns").unwrap();
    let app = dir.0.join("oyez.app");
    bundle::make(&app, &[&main, &oyez], &[&icon], &bundle::info_plist(IDENTIFIER, "0.1.0"), Signing::AdHoc).unwrap();
    let dmg = dir.0.join(release::DMG);
    release::disk_image(&app, &dmg, Signing::AdHoc).unwrap();
    said("codesign", &["--verify", path(&dmg)]);
    let mounted = dir.0.join("mounted");
    said("hdiutil", &["attach", "-nobrowse", "-readonly", "-noautoopen", "-mountpoint", path(&mounted), path(&dmg)]);
    let inside = (
        mounted.join("oyez.app/Contents/MacOS/oyez").is_file(),
        std::fs::read_link(mounted.join("Applications")).ok(),
        said("codesign", &["--verify", "--strict", path(&mounted.join("oyez.app"))]),
    );
    said("hdiutil", &["detach", "-quiet", path(&mounted)]);
    assert!(inside.0, "the app, whole, with oyez inside");
    assert_eq!(inside.1, Some(PathBuf::from("/Applications")), "a link to drag it onto");
    assert!(!dir.0.join("oyez.part.dmg").exists(), "nothing half made left beside it");
    assert!(!dir.0.join("oyez.staging").exists(), "nor what it was made from");
    // Made again over it: replaced.
    release::disk_image(&app, &dmg, Signing::AdHoc).unwrap();
    said("codesign", &["--verify", path(&dmg)]);
}

/// A key pair made for the test, as `openssl` makes them: its private half (DER) and its public
/// point (base64), as the app holds one.
fn test_key(dir: &Path) -> (Vec<u8>, String) {
    let pem = dir.join("test.pem");
    said("openssl", &["ecparam", "-name", "prime256v1", "-genkey", "-noout", "-out", path(&pem)]);
    let private = Command::new("openssl").args(["ec", "-in", path(&pem), "-outform", "DER"]).output().unwrap().stdout;
    let public =
        Command::new("openssl").args(["ec", "-in", path(&pem), "-pubout", "-outform", "DER"]).output().unwrap().stdout;
    // The point is the last 65 bytes of the SubjectPublicKeyInfo.
    (private, oyez_core::base64::encode(&public[public.len() - 65..]))
}

#[test]
fn a_feed_signed_with_a_key_the_app_holds_verifies_and_nothing_else_does() {
    let dir = TempDir::new("feed");
    let (key, point) = test_key(&dir.0);
    let (_, other) = test_key(&folder(dir.0.join("other")));
    let scratch = dir.0.join("scratch");
    let line = release::feed_line("0.1.0", "Never leave an agent waiting.", &[], &"0".repeat(64));
    let signature = release::sign_with(&key, &line, &scratch).unwrap();
    let feed = format!("{line}\n{signature}\n");
    release::feed_verifies_with(&[&point], &feed, &scratch).unwrap();
    release::feed_verifies_with(&[&other, &point], &feed, &scratch).expect("either key, as the spare");
    assert!(release::feed_verifies_with(&[&other], &feed, &scratch).is_err(), "another key's");
    let tampered = feed.replace("0.1.0", "0.1.1");
    assert!(release::feed_verifies_with(&[&point], &tampered, &scratch).is_err(), "a changed byte");
    assert!(release::sign_with(b"not a key", &line, &scratch).is_err(), "a bad key is said");
    assert!(!scratch.join("line").exists() && !scratch.join("signature").exists(), "nothing left on disk");
}

fn folder(path: PathBuf) -> PathBuf {
    std::fs::create_dir_all(&path).unwrap();
    path
}

/// A new repo in `dir`, with `email` as its own identity when given.
fn repo(dir: &Path, email: Option<&str>) -> PathBuf {
    said("git", &["init", "-q", path(dir)]);
    if let Some(email) = email {
        said("git", &["-C", path(dir), "config", "user.name", "oyez test"]);
        said("git", &["-C", path(dir), "config", "user.email", email]);
    }
    dir.to_path_buf()
}

#[test]
fn a_release_commits_as_the_repo_s_own_identity_never_the_global_one() {
    let dir = TempDir::new("identity");
    let oyez = repo(&folder(dir.0.join("oyez")), Some("own@example.com"));
    let who = release::identity(&oyez).unwrap();
    assert_eq!(who, ("oyez test".to_string(), "own@example.com".to_string()));
    let bare = repo(&folder(dir.0.join("bare")), None);
    let why = release::identity(&bare).unwrap_err();
    assert!(why.contains("user.email"), "says what to set, never takes the global one: {why}");
    // A fresh clone has no identity: the commit carries the one given, author and committer.
    let clone = repo(&folder(dir.0.join("clone")), None);
    std::fs::write(clone.join("file"), "a cask").unwrap();
    said("git", &["-C", path(&clone), "add", "file"]);
    release::commit_as(&clone, &who, "oyez 0.1.0").unwrap();
    let made = said("git", &["-C", path(&clone), "log", "-1", "--format=%an <%ae> | %cn <%ce> | %s"]);
    assert_eq!(made.trim(), "oyez test <own@example.com> | oyez test <own@example.com> | oyez 0.1.0");
}

#[test]
fn a_version_writes_its_samples_once() {
    let root = TempDir::new("samples");
    let folder = release::write_samples(&root.0, "0.2.0").unwrap();
    assert_eq!(folder, root.0.join("crates/core/tests/from/0.2.0"));
    assert!(folder.join("app/settings.json").is_file() && folder.join("vault/boards").is_dir());
    let again = release::write_samples(&root.0, "0.2.0").unwrap_err();
    assert!(again.contains("0.2.0") && again.contains("never written over"), "{again}");
    let entries = std::fs::read_dir(folder.parent().unwrap()).unwrap().count();
    assert_eq!(entries, 1, "nothing left beside it");
}

#[test]
fn a_release_is_made_only_with_its_samples() {
    let root = TempDir::new("samples-written");
    let why = release::samples_written(&root.0, "0.2.0").unwrap_err();
    assert!(why.contains("cargo xtask release --samples"), "{why}");
    release::write_samples(&root.0, "0.2.0").unwrap();
    assert_eq!(release::samples_written(&root.0, "0.2.0"), Ok(()));
}

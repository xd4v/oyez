//! oyez putting a release in its own place (`core::install::install_from`), with a real DMG of an
//! app signed here (ad hoc): its own requirement stands for the release's, and Gatekeeper, which
//! accepts only what Apple notarized, is left out. `xtask release` runs it with a release's trust.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use common::TempDir;
use oyez_core::install::{APP, Trust, install_from, sha256};
use oyez_core::updates::{Version, bundle_version};

const IDENTIFIER: &str = "test.oyez.install";

/// What an app signed here is trusted as: oyez's identifier, its signature checked whole.
fn trust() -> Trust {
    Trust { requirement: format!("identifier \"{IDENTIFIER}\""), gatekeeper: false }
}

fn version(text: &str) -> Version {
    Version::parse(text).unwrap()
}

/// An `oyez.app` of `version` in `folder`, signed ad hoc as `identifier`.
fn app(folder: &Path, version: &str, identifier: &str) -> PathBuf {
    let app = folder.join(APP);
    fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
    fs::copy("/usr/bin/true", app.join("Contents/MacOS/oyez-app")).unwrap();
    let plist = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\">\n<dict>\n<key>CFBundleExecutable</key><string>oyez-app</string>\n<key>CFBundleIdentifier</key><string>{identifier}</string>\n<key>CFBundlePackageType</key><string>APPL</string>\n<key>CFBundleShortVersionString</key>\n<string>{version}</string>\n</dict>\n</plist>\n"
    );
    fs::write(app.join("Contents/Info.plist"), plist).unwrap();
    let signed = Command::new("codesign").args(["--force", "--sign", "-"]).arg(&app).output().unwrap();
    assert!(signed.status.success(), "{}", String::from_utf8_lossy(&signed.stderr));
    app
}

/// A DMG holding an `oyez.app` 0.4.0, in `dir`, and its SHA-256. Made once for every test here,
/// then copied: macOS opens an image once at a time, and each update downloads its own.
fn dmg(dir: &TempDir) -> (PathBuf, String) {
    let (made, sum) = made_dmg();
    let copy = dir.0.join("oyez.dmg");
    fs::copy(made, &copy).unwrap();
    (copy, sum.clone())
}

fn made_dmg() -> &'static (PathBuf, String) {
    static DMG: OnceLock<(PathBuf, String)> = OnceLock::new();
    DMG.get_or_init(|| {
        let dir = std::env::temp_dir().join(format!("oyez-install-dmg-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let source = dir.join("source");
        fs::create_dir_all(&source).unwrap();
        app(&source, "0.4.0", IDENTIFIER);
        let dmg = dir.join("oyez.dmg");
        let made = Command::new("hdiutil")
            .args(["create", "-quiet", "-format", "UDZO", "-volname", "oyez", "-srcfolder"])
            .arg(&source)
            .arg(&dmg)
            .output()
            .unwrap();
        assert!(made.status.success(), "{}", String::from_utf8_lossy(&made.stderr));
        let sum = sha256(&dmg).unwrap();
        (dmg, sum)
    })
}

/// A copy of oyez 0.1.0 in a folder of its own, where an update finds it, and a scratch folder.
fn installed(dir: &TempDir) -> (PathBuf, PathBuf) {
    let applications = dir.0.join("Applications");
    fs::create_dir_all(&applications).unwrap();
    (app(&applications, "0.1.0", IDENTIFIER), dir.0.join("scratch"))
}

fn version_of(app: &Path) -> Option<Version> {
    bundle_version(&fs::read_to_string(app.join("Contents/Info.plist")).ok()?)
}

/// Whether anything is still mounted under `scratch`.
fn mounted_under(scratch: &Path) -> bool {
    let info = Command::new("hdiutil").arg("info").output().unwrap();
    String::from_utf8_lossy(&info.stdout).contains(&*scratch.to_string_lossy())
}

#[test]
fn a_release_is_put_in_place_of_the_copy_and_nothing_is_left_behind() {
    let dir = TempDir::new();
    let (app, scratch) = installed(&dir);
    let (dmg, sum) = dmg(&dir);
    assert_eq!(install_from(&dmg, &sum, version("0.4.0"), &app, &trust(), &scratch), Ok(()));
    assert_eq!(version_of(&app), Some(version("0.4.0")), "the new one, at the same path");
    let left: Vec<_> = fs::read_dir(app.parent().unwrap()).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(left, [APP], "the old one gone, nothing beside it");
    assert!(!mounted_under(&scratch), "the DMG put away");
    let verified = Command::new("codesign").args(["--verify", "--strict"]).arg(&app).output().unwrap();
    assert!(verified.status.success(), "its signature whole");
}

#[test]
fn a_download_that_is_not_the_release_changes_nothing() {
    let dir = TempDir::new();
    let (app, scratch) = installed(&dir);
    let (dmg, _) = dmg(&dir);
    let other = "0".repeat(64);
    let why = install_from(&dmg, &other, version("0.4.0"), &app, &trust(), &scratch).unwrap_err();
    assert_eq!(why, "the download is not the release the feed names");
    assert_eq!(version_of(&app), Some(version("0.1.0")));
}

#[test]
fn an_app_not_signed_as_oyez_changes_nothing() {
    let dir = TempDir::new();
    let (app, scratch) = installed(&dir);
    let (dmg, sum) = dmg(&dir);
    let foreign = Trust { requirement: "identifier \"someone.else\"".into(), gatekeeper: false };
    let why = install_from(&dmg, &sum, version("0.4.0"), &app, &foreign, &scratch).unwrap_err();
    assert_eq!(why, "the new oyez is not signed by its developer");
    assert_eq!(version_of(&app), Some(version("0.1.0")));
    assert!(!mounted_under(&scratch), "put away on a refusal too");
    let left: Vec<_> = fs::read_dir(app.parent().unwrap()).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(left, [APP], "no copy left beside it");
}

#[test]
fn a_release_signed_here_is_refused_as_a_release() {
    let dir = TempDir::new();
    let (app, scratch) = installed(&dir);
    let (dmg, sum) = dmg(&dir);
    let why = install_from(&dmg, &sum, version("0.4.0"), &app, &Trust::release(), &scratch).unwrap_err();
    assert_eq!(why, "the new oyez is not signed by its developer", "no Developer ID, no Team ID");
    assert_eq!(version_of(&app), Some(version("0.1.0")));
}

#[test]
fn a_release_holding_another_version_changes_nothing() {
    let dir = TempDir::new();
    let (app, scratch) = installed(&dir);
    let (dmg, sum) = dmg(&dir);
    let why = install_from(&dmg, &sum, version("0.5.0"), &app, &trust(), &scratch).unwrap_err();
    assert_eq!(why, "the release holds oyez 0.4, not 0.5");
    assert_eq!(version_of(&app), Some(version("0.1.0")));
}

#[test]
fn a_dmg_an_update_cut_short_left_open_is_put_away() {
    let dir = TempDir::new();
    let (app, scratch) = installed(&dir);
    let (dmg, sum) = dmg(&dir);
    let left = scratch.join("mount-1-1");
    fs::create_dir_all(&left).unwrap();
    let opened = Command::new("hdiutil")
        .args(["attach", "-nobrowse", "-readonly", "-noautoopen", "-mountpoint"])
        .arg(&left)
        .arg(&dmg)
        .output()
        .unwrap();
    assert!(opened.status.success(), "{}", String::from_utf8_lossy(&opened.stderr));
    // Downloaded again: the image left open is another.
    let again = dir.0.join("again.dmg");
    fs::copy(&dmg, &again).unwrap();
    assert_eq!(install_from(&again, &sum, version("0.4.0"), &app, &trust(), &scratch), Ok(()));
    assert!(!mounted_under(&scratch), "the one left open, put away too");
    assert!(!left.exists());
}

#[test]
fn what_an_update_cut_short_left_beside_the_copy_is_cleared_first() {
    let dir = TempDir::new();
    let (app, scratch) = installed(&dir);
    let left = app.parent().unwrap().join(".oyez-update.app");
    fs::create_dir_all(left.join("Contents")).unwrap();
    let (dmg, sum) = dmg(&dir);
    assert_eq!(install_from(&dmg, &sum, version("0.4.0"), &app, &trust(), &scratch), Ok(()));
    assert!(!left.exists());
    assert_eq!(version_of(&app), Some(version("0.4.0")));
}

/// The whole of it against a real release, as a copy updating itself does: downloaded from GitHub,
/// its SHA-256 as GitHub says it, signed by oyez's team, accepted by Gatekeeper, put in place.
/// Needs the network: `cargo test -p oyez-core --test install -- --ignored`.
#[test]
#[ignore]
fn a_real_release_is_downloaded_checked_and_put_in_place() {
    let dir = TempDir::new();
    let app = dir.0.join("Applications").join(APP);
    fs::create_dir_all(app.join("Contents")).unwrap();
    let dmg = oyez_core::updates::Dmg {
        url: "https://github.com/xd4v/oyez/releases/download/v0.1.1/oyez.dmg".into(),
        sha256: "b4859a3fe09f1faac56a6c9f8aa77a56362166f141a4a04ad34d6c8b8649feb5".into(),
    };
    let updated = oyez_core::install::update(&dmg, version("0.1.1"), &app, &dir.0.join("cache"), "0.1.1");
    assert_eq!(updated, Ok(()));
    assert_eq!(version_of(&app), Some(version("0.1.1")));
    assert!(!dir.0.join("cache/oyez-0.1.1.dmg").exists(), "the download goes");
}

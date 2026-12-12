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
    bundle::make(&app, &[&main, &oyez], &icon, &bundle::info_plist(IDENTIFIER, "0.1.0"), Signing::AdHoc).unwrap();
    let dmg = dir.0.join(release::dmg_name("0.1.0"));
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
    assert!(!dir.0.join("oyez-0.1.0.part.dmg").exists(), "nothing half made left beside it");
    assert!(!dir.0.join("oyez-0.1.0.staging").exists(), "nor what it was made from");
    // Made again over it: replaced.
    release::disk_image(&app, &dmg, Signing::AdHoc).unwrap();
    said("codesign", &["--verify", path(&dmg)]);
}

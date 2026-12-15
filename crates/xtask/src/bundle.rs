//! `oyez.app` (`docs/plans/dev-bundle.md`): the app and `oyez` side by side, its icon and
//! `Info.plist`. Signed ad hoc for this Mac, so macOS gives it what it gives an app
//! (notifications); or with the Developer ID, for every Mac once Apple has notarized it
//! (`xtask::release`, `docs/plans/signing-and-release.md`).

use std::path::{Path, PathBuf};
use std::process::Command;

/// The development bundle's identifier, so it is never taken for the release
/// (`release::IDENTIFIER`).
pub const IDENTIFIER: &str = "local.oyez.dev";
pub const NAME: &str = "oyez";
/// The app's binary, which macOS launches; the command, `oyez`, sits beside it.
pub const EXECUTABLE: &str = "oyez-app";
/// The packages a bundle is built from: the app, and the command beside it.
pub const PACKAGES: [&str; 2] = ["oyez-app", "oyez-cli"];
/// GPUI's floor.
pub const MINIMUM_MACOS: &str = "10.15.7";

/// How a bundle is signed: ad hoc, for this Mac alone, or with the Developer ID identity named by
/// its certificate's SHA-1, with the hardened runtime and a secure timestamp, as notarization
/// asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signing<'a> {
    AdHoc,
    DeveloperId(&'a str),
}

impl Signing<'_> {
    /// `codesign`'s arguments, before the path it signs.
    pub fn args(&self) -> Vec<String> {
        let args: &[&str] = match self {
            Signing::AdHoc => &["--force", "--sign", "-", "--timestamp=none"],
            Signing::DeveloperId(sha1) => &["--force", "--sign", sha1, "--timestamp", "--options", "runtime"],
        };
        args.iter().map(|arg| arg.to_string()).collect()
    }

    /// `codesign`'s arguments for a disk image: no runtime, which is code's.
    pub fn disk_image_args(&self) -> Vec<String> {
        let mut args = self.args();
        if let Some(at) = args.iter().position(|arg| arg == "--options") {
            args.drain(at..at + 2);
        }
        args
    }
}

/// The bundle's `Info.plist`: its identifier, and the workspace's version.
pub fn info_plist(identifier: &str, version: &str) -> String {
    let pairs = [
        ("CFBundleIdentifier", identifier),
        ("CFBundleName", NAME),
        ("CFBundleDisplayName", NAME),
        ("CFBundleExecutable", EXECUTABLE),
        ("CFBundleIconFile", "AppIcon"),
        ("CFBundlePackageType", "APPL"),
        ("CFBundleShortVersionString", version),
        ("CFBundleVersion", version),
        ("CFBundleInfoDictionaryVersion", "6.0"),
        ("LSMinimumSystemVersion", MINIMUM_MACOS),
        ("LSApplicationCategoryType", "public.app-category.developer-tools"),
        ("NSPrincipalClass", "NSApplication"),
    ];
    let mut plist = String::from(concat!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
        "<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n",
        "<plist version=\"1.0\">\n<dict>\n",
    ));
    for (key, value) in pairs {
        plist.push_str(&format!("\t<key>{key}</key>\n\t<string>{}</string>\n", escaped(value)));
    }
    plist.push_str("\t<key>NSHighResolutionCapable</key>\n\t<true/>\n</dict>\n</plist>\n");
    plist
}

/// Text as XML holds it.
fn escaped(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// Makes the bundle at `app` from `binaries` (the app's first), `resources` (its icon,
/// `AppIcon.icns`, and the licences, each kept under its name) and `plist`: assembled
/// beside it, signed as `signing` says and verified, then swapped in, so a failure leaves the old
/// one whole.
pub fn make(app: &Path, binaries: &[&Path], resources: &[&Path], plist: &str, signing: Signing) -> Result<(), String> {
    let part = app.with_extension("app.part");
    let _ = std::fs::remove_dir_all(&part);
    if let Err(why) = assemble(&part, binaries, resources, plist).and_then(|()| sign(&part, binaries, signing)) {
        let _ = std::fs::remove_dir_all(&part);
        return Err(why);
    }
    // The old one goes only once the new one is whole and signed.
    if app.exists() {
        std::fs::remove_dir_all(app).map_err(|e| format!("{}: {e}", app.display()))?;
    }
    std::fs::rename(&part, app).map_err(|e| format!("{}: {e}", app.display()))
}

/// Copies the bundle `app` into `folder` (`/Applications`), keeping its signature (`ditto`): beside
/// the one there, then swapped in, so a failure leaves the old one whole. Where it went.
pub fn install(app: &Path, folder: &Path) -> Result<PathBuf, String> {
    let name = app.file_name().ok_or_else(|| format!("{} is no bundle", app.display()))?;
    let installed = folder.join(name);
    let part = installed.with_extension("app.part");
    let _ = std::fs::remove_dir_all(&part);
    let copied = Command::new("ditto").arg(app).arg(&part).output().map_err(|e| format!("ditto: {e}"))?;
    if !copied.status.success() {
        let _ = std::fs::remove_dir_all(&part);
        return Err(format!("ditto {}: {}", part.display(), String::from_utf8_lossy(&copied.stderr).trim()));
    }
    // The old one goes only once the new one is whole.
    if installed.exists() {
        std::fs::remove_dir_all(&installed).map_err(failed(&installed))?;
    }
    std::fs::rename(&part, &installed).map_err(failed(&installed))?;
    Ok(installed)
}

/// An IO error, said with the path it was about.
fn failed(path: &Path) -> impl Fn(std::io::Error) -> String + '_ {
    move |e| format!("{}: {e}", path.display())
}

fn assemble(part: &Path, binaries: &[&Path], resources: &[&Path], plist: &str) -> Result<(), String> {
    let contents = part.join("Contents");
    for folder in ["MacOS", "Resources"] {
        std::fs::create_dir_all(contents.join(folder)).map_err(failed(&contents))?;
    }
    let copy = |file: &Path, folder: &str| {
        let name = file.file_name().ok_or_else(|| format!("{} is not a file", file.display()))?;
        std::fs::copy(file, contents.join(folder).join(name)).map_err(failed(file))
    };
    for binary in binaries {
        copy(binary, "MacOS")?;
    }
    for resource in resources {
        copy(resource, "Resources")?;
    }
    std::fs::write(contents.join("Info.plist"), plist).map_err(failed(&contents))
}

/// Signs the helpers (`oyez`) first, then the app, which seals them; then verifies it.
fn sign(part: &Path, binaries: &[&Path], signing: Signing) -> Result<(), String> {
    let codesign = |args: &[&str], path: &Path| {
        let out = Command::new("codesign").args(args).arg(path).output().map_err(|e| format!("codesign: {e}"))?;
        match out.status.success() {
            true => Ok(()),
            false => Err(format!("codesign {}: {}", path.display(), String::from_utf8_lossy(&out.stderr).trim())),
        }
    };
    let args = signing.args();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    for helper in binaries.iter().skip(1).filter_map(|binary| binary.file_name()) {
        codesign(&args, &part.join("Contents/MacOS").join(helper))?;
    }
    codesign(&args, part)?;
    codesign(&["--verify", "--strict"], part)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ad_hoc_signs_for_this_mac_alone_without_asking_apple_the_time() {
        assert_eq!(Signing::AdHoc.args(), ["--force", "--sign", "-", "--timestamp=none"]);
    }

    #[test]
    fn a_developer_id_signs_with_the_hardened_runtime_and_apple_s_timestamp() {
        let args = Signing::DeveloperId("0123ABCD").args();
        assert_eq!(args, ["--force", "--sign", "0123ABCD", "--timestamp", "--options", "runtime"]);
    }

    #[test]
    fn a_disk_image_is_signed_without_the_runtime_which_is_code_s() {
        assert_eq!(
            Signing::DeveloperId("0123ABCD").disk_image_args(),
            ["--force", "--sign", "0123ABCD", "--timestamp"]
        );
        assert_eq!(Signing::AdHoc.disk_image_args(), Signing::AdHoc.args());
    }
}

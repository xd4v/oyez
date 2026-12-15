//! oyez putting a release in its own place (`docs/plans/app-updates.md`, "oyez updates itself"):
//! a copy from the DMG on a Mac without Homebrew. The DMG the signed feed names is downloaded and
//! checked (its SHA-256, the app inside signed by oyez's developer, Gatekeeper's verdict, its
//! version); the app is copied beside this copy and swapped with it in one step, so a crash leaves
//! the old one or the new one, never half of each. What cannot be done is said, and nothing changes.

use std::ffi::CString;
use std::io::Read;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use crate::process::output_within;
use crate::updates::{Dmg, RELEASE_IDENTIFIER, Version, bundle_version};

/// The app in every release's DMG, and the name of every copy.
pub const APP: &str = "oyez.app";

/// oyez's developer, as Apple knows them: the Team ID every release is signed with.
pub const TEAM: &str = "3HSSNU456Z";

/// Why this copy cannot be put in place: said, with the release's page to download it by hand.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Blocked {
    /// Run from where it was downloaded or from its DMG: macOS runs such a copy from a hidden
    /// place of its own (App Translocation), which cannot be changed.
    NotInApplications,
    /// The folder it is in, or the app, is not this user's to change.
    NotYours(PathBuf),
}

/// Whether the copy at `app` can be replaced, from whether a path is `writable` by this user.
pub fn blocked(app: &Path, writable: impl Fn(&Path) -> bool) -> Option<Blocked> {
    let hidden = app.components().any(|part| part.as_os_str() == "AppTranslocation") || app.starts_with("/Volumes");
    let folder = app.parent().filter(|_| !hidden);
    let Some(folder) = folder else { return Some(Blocked::NotInApplications) };
    // The folder, to swap the two in it; the app, to take the old one away after.
    (!writable(folder) || !writable(app)).then(|| Blocked::NotYours(folder.to_path_buf()))
}

/// Whether this user may change what is at `path` (`access(2)`'s `W_OK`).
pub fn writable(path: &Path) -> bool {
    const W_OK: i32 = 2;
    unsafe extern "C" {
        fn access(path: *const std::ffi::c_char, mode: i32) -> i32;
    }
    let Ok(path) = CString::new(path.as_os_str().as_bytes()) else { return false };
    // SAFETY: `path` is a NUL-terminated string that lives through the call.
    unsafe { access(path.as_ptr(), W_OK) == 0 }
}

impl Blocked {
    /// What the status bar says, before its *download*.
    pub fn said(&self) -> String {
        match self {
            Blocked::NotInApplications => {
                say!("oyez updates itself only from Applications: move it there, or download the update by hand.")
            }
            Blocked::NotYours(folder) => {
                let name = crate::words::named(folder);
                say!(
                    "oyez could not update itself: macOS does not let you change the {name} folder. Download the update by hand."
                )
            }
        }
    }
}

/// What the new app must be to be put in place: its code signing requirement, and whether
/// Gatekeeper must accept it (a release's always; only tests, with an app signed here, not).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trust {
    pub requirement: String,
    pub gatekeeper: bool,
}

impl Trust {
    /// A release's: signed with a Developer ID of oyez's team, as oyez, and accepted by Gatekeeper.
    pub fn release() -> Trust {
        let requirement = format!(
            "anchor apple generic and identifier \"{RELEASE_IDENTIFIER}\" and certificate leaf[subject.OU] = \"{TEAM}\""
        );
        Trust { requirement, gatekeeper: true }
    }
}

/// The name of the new app while it is copied and checked beside the copy, then of the old one
/// once they are swapped, until it is taken away.
const STAGED: &str = ".oyez-update.app";

/// The longest each of the system's tools is given (opening the DMG checks it whole).
const TOOL_TIMEOUT: Duration = Duration::from_secs(5 * 60);

/// Puts the app in the DMG at `dmg` in place of the copy at `app`, once `dmg` is the release the
/// feed names (`sha256`) and its app is `version` and trusted as `trust` says. `scratch` is a
/// folder of oyez's own to open the DMG in. `Err` says why, and then nothing has changed.
pub fn install_from(
    dmg: &Path,
    sha256: &str,
    version: Version,
    app: &Path,
    trust: &Trust,
    scratch: &Path,
) -> Result<(), String> {
    let folder = app.parent().ok_or_else(|| say!("{} is in no folder", app.display()))?;
    let staged = folder.join(STAGED);
    // An update cut short (a crash, a power cut) may have left one: never half of anything.
    take_away(&staged)?;
    let sum = self::sha256(dmg).map_err(|e| say!("the download could not be read ({})", crate::words::unread(&e)))?;
    if !sum.eq_ignore_ascii_case(sha256) {
        return Err(say!("the download is not the release the feed names"));
    }
    let mounted = Mounted::attach(dmg, scratch)?;
    let source = mounted.0.join(APP);
    if !source.is_dir() {
        return Err(say!("the release holds no {APP}"));
    }
    // What is checked is the copy that goes in place, never the DMG it came from.
    ran(Command::new("/usr/bin/ditto").arg(&source).arg(&staged)).map_err(|why| {
        let _ = std::fs::remove_dir_all(&staged);
        crate::words::Trouble::new(say!("the new oyez could not be copied out of the download"))
            .printed(why)
            .to_string()
    })?;
    drop(mounted);
    if let Err(why) = check(&staged, version, trust) {
        let _ = std::fs::remove_dir_all(&staged);
        return Err(why);
    }
    if let Err(e) = swap(&staged, app) {
        let _ = std::fs::remove_dir_all(&staged);
        return Err(say!("the new oyez could not be put in place ({})", crate::words::disk(&e)));
    }
    // The old one, now beside the new: one left (a file held open) goes at the next update.
    let _ = std::fs::remove_dir_all(&staged);
    Ok(())
}

/// The most of a DMG downloaded, in bytes: a release is about 30 MB, and a download stops past this.
pub const MAX_DMG: u64 = 512 * 1024 * 1024;

/// Updates the copy at `app` to `version` from its release's `dmg`: downloaded into `cache` (a
/// folder of oyez's own), then put in place as `install_from` does, with a release's trust; the
/// download goes either way. `Err` is what the status bar says, and then nothing has changed.
pub fn update(dmg: &Dmg, version: Version, app: &Path, cache: &Path, running: &str) -> Result<(), String> {
    let file = cache.join(format!("oyez-{version}.dmg"));
    let installed = download(&dmg.url, &file, running)
        .and_then(|()| install_from(&file, &dmg.sha256, version, app, &Trust::release(), cache));
    let _ = std::fs::remove_file(&file);
    installed.map_err(|why| {
        let why = crate::words::Trouble::read(&why);
        let said = crate::words::Trouble::new(say!("oyez could not update itself: {}.", why.words));
        said.printed(why.output.unwrap_or_default()).to_string()
    })
}

/// Downloads `url` to `to` with the system's `curl`, as `oyez/<running>`: HTTPS only, never
/// prompting, bounded in time and size. Why not, as curl says it.
fn download(url: &str, to: &Path, running: &str) -> Result<(), String> {
    let folder = to.parent().unwrap_or(to);
    std::fs::create_dir_all(folder).map_err(|e| say!("its folder could not be made ({})", crate::words::disk(&e)))?;
    crate::updates::https(url, running, 30 * 60, MAX_DMG, &["--output", &to.to_string_lossy()]).map(|_| ()).map_err(
        |why| match crate::sync::is_offline(&why) {
            true => say!("it could not be downloaded: this Mac seems offline"),
            false => crate::words::Trouble::new(say!("it could not be downloaded")).printed(why).to_string(),
        },
    )
}

/// Whether the app at `app` is the one to put in place: signed as `trust` asks, accepted by
/// Gatekeeper when it must be, and of `version`.
fn check(app: &Path, version: Version, trust: &Trust) -> Result<(), String> {
    let requirement = format!("-R={}", trust.requirement);
    ran(Command::new("/usr/bin/codesign").args(["--verify", "--deep", "--strict", &requirement]).arg(app))
        .map_err(|_| say!("the new oyez is not signed by its developer"))?;
    if trust.gatekeeper {
        ran(Command::new("/usr/sbin/spctl").args(["--assess", "--type", "execute"]).arg(app))
            .map_err(|_| say!("Gatekeeper refused the new oyez"))?;
    }
    let plist = std::fs::read_to_string(app.join("Contents/Info.plist")).unwrap_or_default();
    match bundle_version(&plist) {
        Some(there) if there == version => Ok(()),
        Some(there) => Err(say!("the release holds oyez {}, not {}", there.said(), version.said())),
        None => Err(say!("the release holds no version oyez can read")),
    }
}

/// Takes away what is at `path`, if anything.
fn take_away(path: &Path) -> Result<(), String> {
    match std::fs::remove_dir_all(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            Err(say!("what an earlier update left could not be cleared ({})", crate::words::disk(&e)))
        }
        _ => Ok(()),
    }
}

/// Runs one of the system's tools, never asking anything, within its time: why not, in its words.
fn ran(command: &mut Command) -> Result<(), String> {
    let program = command.get_program().to_string_lossy().into_owned();
    // Taken whole, its arguments with it: `output_within` runs a command it owns.
    let command = std::mem::replace(command, Command::new(&program));
    match output_within(command, TOOL_TIMEOUT) {
        Ok(Some(out)) if out.status.success() => Ok(()),
        Ok(Some(out)) => {
            let said = String::from_utf8_lossy(&out.stderr);
            let last = said.lines().map(str::trim).rfind(|line| !line.is_empty());
            Err(last.map_or_else(|| say!("{program} said no, and nothing more"), String::from))
        }
        Ok(None) => Err(say!("{program} took more than 5 minutes")),
        Err(e) => Err(say!("{program} would not start ({})", crate::words::disk(&e))),
    }
}

/// A DMG opened read-only where only oyez looks, never shown in Finder; put away when dropped.
struct Mounted(PathBuf);

impl Mounted {
    fn attach(dmg: &Path, scratch: &Path) -> Result<Mounted, String> {
        // One an update cut short left open goes first: each crash would leave one more.
        for left in std::fs::read_dir(scratch).into_iter().flatten().flatten() {
            if left.file_name().to_string_lossy().starts_with("mount-") {
                drop(Mounted(left.path()));
            }
        }
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
        let at = scratch.join(format!("mount-{}-{}", std::process::id(), nanos.as_nanos()));
        std::fs::create_dir_all(&at).map_err(|e| say!("its folder could not be made ({})", crate::words::disk(&e)))?;
        let attach = ["attach", "-nobrowse", "-readonly", "-noautoopen", "-mountpoint"];
        match ran(Command::new("/usr/bin/hdiutil").args(attach).arg(&at).arg(dmg)) {
            Ok(()) => Ok(Mounted(at)),
            Err(why) => {
                let _ = std::fs::remove_dir(&at);
                Err(crate::words::Trouble::new(say!("the release could not be opened")).printed(why).to_string())
            }
        }
    }
}

impl Drop for Mounted {
    fn drop(&mut self) {
        // Nothing to say if it fails: read-only and out of sight, it goes at the next restart.
        let _ = ran(Command::new("/usr/bin/hdiutil").args(["detach", "-force", "-quiet"]).arg(&self.0));
        let _ = std::fs::remove_dir(&self.0);
    }
}

/// Swaps what is at `a` and `b` in one step of the file system (`renamex_np`'s `RENAME_SWAP`):
/// there is never a moment with neither, nor half of one.
fn swap(a: &Path, b: &Path) -> std::io::Result<()> {
    const RENAME_SWAP: u32 = 0x2;
    unsafe extern "C" {
        fn renamex_np(from: *const std::ffi::c_char, to: *const std::ffi::c_char, flags: u32) -> i32;
    }
    let path = |path: &Path| CString::new(path.as_os_str().as_bytes()).map_err(std::io::Error::other);
    let (a, b) = (path(a)?, path(b)?);
    // SAFETY: both are NUL-terminated strings that live through the call.
    match unsafe { renamex_np(a.as_ptr(), b.as_ptr(), RENAME_SWAP) } {
        0 => Ok(()),
        _ => Err(std::io::Error::last_os_error()),
    }
}

/// `oyez install-release <dmg> <sha256> <version> <app>`: what each release's review asks every
/// release before it, so a release no copy out there could install is never published
/// (`xtask release --upgrades`). Not in the help: it is for that check alone.
pub const COMMAND: &str = "install-release";

/// What `oyez install-release` was given: the DMG, its SHA-256, its version, and the copy to put it
/// in place of, which must be an `oyez.app`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    pub dmg: PathBuf,
    pub sha256: String,
    pub version: Version,
    pub app: PathBuf,
}

/// Reads `oyez install-release`'s arguments; why not, as its usage.
pub fn asked(args: &[String]) -> Result<Asked, String> {
    let usage = || format!("usage: oyez {COMMAND} <dmg> <sha256> <version> <path to {APP}>");
    let [dmg, sha256, version, app] = args else { return Err(usage()) };
    let version = Version::parse(version).ok_or_else(usage)?;
    let app = PathBuf::from(app);
    if app.file_name().is_none_or(|name| name != APP) {
        return Err(usage());
    }
    Ok(Asked { dmg: dmg.into(), sha256: sha256.clone(), version, app })
}

/// The SHA-256 of the file at `path`, in lowercase hex, by the system's CommonCrypto.
pub fn sha256(path: &Path) -> std::io::Result<String> {
    // `CC_SHA256_CTX`, as `<CommonCrypto/CommonDigest.h>` declares it.
    #[repr(C)]
    struct Context {
        count: [u32; 2],
        hash: [u32; 8],
        wbuf: [u32; 16],
    }
    unsafe extern "C" {
        fn CC_SHA256_Init(context: *mut Context) -> i32;
        fn CC_SHA256_Update(context: *mut Context, data: *const u8, len: u32) -> i32;
        fn CC_SHA256_Final(digest: *mut u8, context: *mut Context) -> i32;
    }
    let mut file = std::fs::File::open(path)?;
    let mut context = Context { count: [0; 2], hash: [0; 8], wbuf: [0; 16] };
    // SAFETY: `context` is a `CC_SHA256_CTX` to set up.
    unsafe { CC_SHA256_Init(&mut context) };
    let mut chunk = vec![0u8; 1 << 20];
    loop {
        let read = file.read(&mut chunk)?;
        if read == 0 {
            break;
        }
        // SAFETY: the first `read` bytes of `chunk` are filled, and `read` fits a u32 (1 MiB).
        unsafe { CC_SHA256_Update(&mut context, chunk.as_ptr(), read as u32) };
    }
    let mut digest = [0u8; 32];
    // SAFETY: `digest` has the 32 bytes a SHA-256 is.
    unsafe { CC_SHA256_Final(digest.as_mut_ptr(), &mut context) };
    Ok(digest.iter().map(|byte| format!("{byte:02x}")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copy_in_a_folder_of_its_own_can_be_replaced() {
        let app = Path::new("/Applications/oyez.app");
        assert_eq!(blocked(app, |_| true), None);
        assert_eq!(blocked(Path::new("/Users/d/Applications/oyez.app"), |_| true), None, "the user's own");
    }

    #[test]
    fn a_copy_run_from_where_macos_hides_it_or_its_dmg_cannot() {
        let translocated = Path::new("/private/var/folders/x/T/AppTranslocation/1A2B/d/oyez.app");
        assert_eq!(blocked(translocated, |_| true), Some(Blocked::NotInApplications));
        assert_eq!(blocked(Path::new("/Volumes/oyez/oyez.app"), |_| true), Some(Blocked::NotInApplications));
    }

    #[test]
    fn a_copy_in_a_folder_not_yours_cannot() {
        let app = Path::new("/Applications/oyez.app");
        let not = |path: &'static str| move |at: &Path| at != Path::new(path);
        assert_eq!(blocked(app, not("/Applications")), Some(Blocked::NotYours("/Applications".into())));
        assert_eq!(blocked(app, not("/Applications/oyez.app")), Some(Blocked::NotYours("/Applications".into())));
    }

    #[test]
    fn what_blocks_it_is_said() {
        assert_eq!(
            Blocked::NotInApplications.said(),
            "oyez updates itself only from Applications: move it there, or download the update by hand."
        );
        assert_eq!(
            Blocked::NotYours("/Applications".into()).said(),
            "oyez could not update itself: macOS does not let you change the Applications folder. Download the update by hand."
        );
    }

    #[test]
    fn a_release_is_trusted_only_signed_by_oyezs_team_as_oyez() {
        let trust = Trust::release();
        assert_eq!(
            trust.requirement,
            "anchor apple generic and identifier \"sh.oyez.app\" and certificate leaf[subject.OU] = \"3HSSNU456Z\""
        );
        assert!(trust.gatekeeper);
    }

    fn args(given: &[&str]) -> Vec<String> {
        given.iter().map(|arg| arg.to_string()).collect()
    }

    #[test]
    fn install_release_reads_a_dmg_its_sha256_its_version_and_the_copy() {
        let given = args(&["/t/oyez.dmg", "ABCD", "0.4.0", "/t/updater/oyez.app"]);
        assert_eq!(
            asked(&given),
            Ok(Asked {
                dmg: "/t/oyez.dmg".into(),
                sha256: "ABCD".into(),
                version: Version::parse("0.4.0").unwrap(),
                app: "/t/updater/oyez.app".into(),
            })
        );
    }

    #[test]
    fn install_release_refuses_anything_else_with_its_usage() {
        let usage = "usage: oyez install-release <dmg> <sha256> <version> <path to oyez.app>";
        for given in [
            args(&[]),
            args(&["/t/oyez.dmg", "ABCD", "0.4.0"]),
            args(&["/t/oyez.dmg", "ABCD", "v0.4.0", "/t/oyez.app"]),
            args(&["/t/oyez.dmg", "ABCD", "0.4.0", "/Applications/Safari.app"]),
            args(&["/t/oyez.dmg", "ABCD", "0.4.0", "/t/oyez.app", "more"]),
        ] {
            assert_eq!(asked(&given), Err(usage.to_string()), "{given:?}");
        }
    }

    #[test]
    fn a_files_sha256_is_the_systems() {
        let file = std::env::temp_dir().join(format!("oyez-sha-{}", std::process::id()));
        std::fs::write(&file, "abc").unwrap();
        let sum = sha256(&file).unwrap();
        std::fs::remove_file(&file).unwrap();
        assert_eq!(sum, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }
}

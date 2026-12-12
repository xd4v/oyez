//! Telling you of a new oyez (`docs/plans/app-updates.md`): the signed feed on `oyez.sh` read,
//! checked and compared with the running version, and what the status bar says of it. Pure: the
//! app fetches the feed, checks its signature with the system, and runs Homebrew.

use std::fmt;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use crate::json::Json;

/// A release's version, `major.minor.patch`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl Version {
    /// `0.4.0`; `None` for anything else (`v0.4.0`, `0.4`, `0.4.0-beta`).
    pub fn parse(text: &str) -> Option<Version> {
        let number = |part: &str| {
            (!part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit())).then(|| part.parse().ok()).flatten()
        };
        let mut parts = text.split('.');
        let version =
            Version { major: number(parts.next()?)?, minor: number(parts.next()?)?, patch: number(parts.next()?)? };
        parts.next().is_none().then_some(version)
    }
}

impl Version {
    /// As the status bar says it: `0.4` for `0.4.0`, `0.4.1` as it is.
    pub fn said(&self) -> String {
        match self.patch {
            0 => format!("{}.{}", self.major, self.minor),
            _ => self.to_string(),
        }
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// The latest release, as the feed says it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub version: Version,
    /// One change a user would feel, a few words: the banner's line.
    pub headline: String,
    /// Its page on the site, always under `SITE`.
    pub notes: String,
}

/// The public halves of the feed's keys (ECDSA P-256, uncompressed points, base64), made on 13
/// December 2026: the main one, whose private half signs every feed, then the spare, kept only in
/// the encrypted backup to take over if the main one is lost or leaks. A feed either verifies is
/// read. Never removed while a copy in use may trust it.
pub const FEED_KEYS: &[&str] = &[
    "BNjqsK+hRzd9fClM6uGUY9J9pLGoWa9NlLQKEiuvNVfNwdIkvZU06jAbfQu1CmxvlKBQpaECP3yq3LSbIWqim+0=",
    "BNBgy2p7MOPy69i1eIFNvgsQJTbfeySOpt/gVUe/Q7B1ZNfQpAhylg6Ru3vlmqYgGhze/lB3lZmBUSPVRpSOZp0=",
];

/// Where every copy asks what is out, for as long as it is in use: never moved.
pub const FEED: &str = "https://oyez.sh/releases/latest.txt";

/// The bundle identifier of a release (M6.1, `docs/plans/signing-and-release.md`): only a
/// release checks on its own; a development bundle or `cargo run` checks when asked.
pub const RELEASE_IDENTIFIER: &str = "sh.oyez.app";

/// How long after launch a release first checks on its own, then how often it checks again.
pub const CHECK_AFTER_LAUNCH: Duration = Duration::from_secs(60);
pub const CHECK_EVERY: Duration = Duration::from_secs(24 * 60 * 60);

/// The longest Homebrew is given to update oyez: past it, stopped and said.
pub const UPGRADE_TIMEOUT: Duration = Duration::from_secs(10 * 60);

/// Fetches the feed with the system's `curl`, as `oyez/<running>`: HTTPS only, never prompting,
/// bounded in time and size. Why not, as curl says it.
pub fn fetch(running: &str) -> Result<String, String> {
    let fetched = crate::process::curl(&[
        "--proto",
        "=https",
        "--proto-redir",
        "=https",
        "--max-time",
        "20",
        "--max-filesize",
        &MAX_FEED.to_string(),
        "--user-agent",
        &format!("oyez/{running}"),
        FEED,
    ])?;
    String::from_utf8(fetched).map_err(|_| "the feed is not text".to_string())
}

/// Runs Homebrew's upgrade of oyez in `login_shell` (`machine::login_shell`), never prompting,
/// its tap refreshed first so a release just out is seen; `Err` is what the status bar says.
/// Never quits oyez: the cask has no `uninstall quit:`.
pub fn upgrade(login_shell: &[String]) -> Result<(), String> {
    let (shell, given) = login_shell.split_first().ok_or("oyez could not update: no shell to run Homebrew in")?;
    let mut command = Command::new(shell);
    command.args(given).arg(BREW_UPGRADE).env("HOMEBREW_AUTO_UPDATE_SECS", "0").env("HOMEBREW_NO_ENV_HINTS", "1");
    match crate::process::output_within_group(command, UPGRADE_TIMEOUT) {
        Ok(Some(ran)) if ran.status.success() => Ok(()),
        Ok(Some(ran)) => {
            let mut said = String::from_utf8_lossy(&ran.stdout).into_owned();
            said.push_str(&String::from_utf8_lossy(&ran.stderr));
            Err(failed_said(&said))
        }
        Ok(None) => Err("oyez could not update: Homebrew took more than 10 minutes".to_string()),
        Err(e) => Err(format!("oyez could not update: cannot run {shell}: {e}")),
    }
}

/// The most of a feed read, in bytes: a release is a line, and a fetch stops past this.
pub const MAX_FEED: usize = 16 * 1024;

/// Where every link the feed gives must go.
pub const SITE: &str = "https://oyez.sh/";

/// Why a feed was not used: it is refused whole, never half read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    /// No signature, or one that no key of the app's verifies.
    NotVerified,
    /// Signed, but not a release oyez can read.
    Unreadable,
    /// Signed, but its notes are not on `SITE`.
    LinksAway,
}

/// What a check found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Checked {
    /// A release newer than the one running.
    Out(Release),
    /// Nothing newer: the same, or older (an old feed replayed can only delay a notice).
    UpToDate,
    /// The feed could not be fetched (offline, the site down): why, as the system says it.
    Unreachable(String),
    Refused(Refused),
}

/// What a check of the feed, `fetched` or not, finds for the `running` version.
pub fn checked(running: Version, fetched: Result<String, String>, verifies: impl Fn(&[u8], &[u8]) -> bool) -> Checked {
    let feed = match fetched {
        Ok(feed) => feed,
        Err(why) => return Checked::Unreachable(why),
    };
    match read(&feed, verifies) {
        Ok(release) if release.version > running => Checked::Out(release),
        Ok(_) => Checked::UpToDate,
        Err(refused) => Checked::Refused(refused),
    }
}

impl Checked {
    /// What the status bar says of it; a check of its own (not `asked` from the menu) says
    /// nothing when nothing is newer or the feed was not reached, as it tries again later.
    pub fn said(&self, asked: bool) -> Option<String> {
        let feed = "oyez\u{2019}s update feed";
        match self {
            Checked::Out(release) => Some(out_said(release.version)),
            Checked::UpToDate => asked.then(|| "oyez is up to date".to_string()),
            Checked::Unreachable(why) => asked.then(|| format!("could not check for updates: {why}")),
            Checked::Refused(Refused::NotVerified) => Some(format!("{feed} did not verify, ignored")),
            Checked::Refused(Refused::Unreadable) => Some(format!("{feed} could not be read, ignored")),
            Checked::Refused(Refused::LinksAway) => Some(format!("{feed} links away from oyez.sh, ignored")),
        }
    }
}

/// How this copy of oyez came, so how it updates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Installed {
    /// `brew install --cask oyez`: its folder under a Homebrew prefix's `Caskroom`.
    Homebrew,
    /// The DMG, or anything else: its release page on GitHub, never the site, so a site taken
    /// over cannot reach what oyez points you at.
    Download,
}

/// What *update* does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Update {
    /// Runs this, with the login shell's `PATH`, and never quits oyez.
    Run(&'static str),
    /// Opens this in the browser.
    Open(&'static str),
}

/// How this copy came, from whether a path `exists`.
pub fn installed(exists: impl Fn(&Path) -> bool) -> Installed {
    match CASKROOMS.iter().any(|caskroom| exists(Path::new(caskroom))) {
        true => Installed::Homebrew,
        false => Installed::Download,
    }
}

/// What updates a copy Homebrew keeps.
const BREW_UPGRADE: &str = "brew upgrade --cask oyez";

/// Where Homebrew keeps oyez's cask, on Apple silicon and on Intel.
const CASKROOMS: [&str; 2] = ["/opt/homebrew/Caskroom/oyez", "/usr/local/Caskroom/oyez"];

impl Installed {
    /// What Settings › General says of how this copy updates, and where in it a command is, to
    /// show as one.
    pub fn how_it_updates(self) -> (String, Option<std::ops::Range<usize>>) {
        const KEEP: &str = "Your agents keep working.";
        match self {
            Installed::Homebrew => {
                let said = format!("Installed with Homebrew: updates run {BREW_UPGRADE}. {KEEP}");
                let at = said.find(BREW_UPGRADE).map(|start| start..start + BREW_UPGRADE.len());
                (said, at)
            }
            Installed::Download => (format!("Downloaded: updates open the latest release on GitHub. {KEEP}"), None),
        }
    }

    pub fn update(self) -> Update {
        match self {
            Installed::Homebrew => Update::Run(BREW_UPGRADE),
            Installed::Download => Update::Open("https://github.com/xd4v/oyez/releases/latest"),
        }
    }
}

/// The status bar when a newer release is out, before its *update*.
pub fn out_said(version: Version) -> String {
    format!("oyez {} is out", version.said())
}

/// The status bar while Homebrew updates oyez.
pub fn updating_said(to: Version) -> String {
    format!("updating oyez to {}", to.said())
}

/// The status bar when Homebrew could not: its last line, as what it said last says why.
pub fn failed_said(output: &str) -> String {
    match output.lines().map(str::trim).rfind(|line| !line.is_empty()) {
        Some(line) => format!("oyez could not update: {line}"),
        None => "oyez could not update".to_string(),
    }
}

/// The version in a bundle's `Info.plist`, as written: what is on disk now, whatever runs.
pub fn bundle_version(plist: &str) -> Option<Version> {
    let (_, after) = plist.split_once("<key>CFBundleShortVersionString</key>")?;
    let value = after.trim_start().strip_prefix("<string>")?.split_once("</string>")?.0;
    Version::parse(value.trim())
}

/// The status bar once Homebrew put the new oyez in place.
pub fn installed_said(version: Version) -> String {
    format!("oyez {} installed, from your next launch", version.said())
}

/// The status bar when Homebrew ran but had nothing newer: its tap not yet told of the release.
pub fn not_yet_said(version: Version) -> String {
    format!("Homebrew has no oyez {} yet: try again later", version.said())
}

/// The feed (`releases/latest.txt`): the release on its first line, as JSON, and the signature
/// of that line's exact bytes on the second, in base64. `verifies` is asked of the line and the
/// signature before anything in the line is read.
pub fn read(feed: &str, verifies: impl Fn(&[u8], &[u8]) -> bool) -> Result<Release, Refused> {
    if feed.len() > MAX_FEED {
        return Err(Refused::Unreadable);
    }
    let (line, rest) = feed.split_once('\n').ok_or(Refused::NotVerified)?;
    let signature = rest.lines().next().map(str::trim).unwrap_or_default();
    let signature = crate::base64::decode(signature.as_bytes()).ok_or(Refused::NotVerified)?;
    if signature.is_empty() || !verifies(line.as_bytes(), &signature) {
        return Err(Refused::NotVerified);
    }
    let release = Json::parse(line).map_err(|_| Refused::Unreadable)?;
    let text = |key: &str| release.get(key).and_then(Json::as_str).map(str::trim).filter(|text| !text.is_empty());
    let version = text("version").and_then(Version::parse).ok_or(Refused::Unreadable)?;
    let headline = text("headline").ok_or(Refused::Unreadable)?;
    let notes = text("notes").ok_or(Refused::Unreadable)?;
    if !notes.starts_with(SITE) {
        return Err(Refused::LinksAway);
    }
    Ok(Release { version, headline: headline.to_string(), notes: notes.to_string() })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn version(text: &str) -> Version {
        Version::parse(text).unwrap()
    }

    #[test]
    fn a_version_is_three_numbers_and_nothing_else() {
        assert_eq!(version("0.4.0"), Version { major: 0, minor: 4, patch: 0 });
        assert_eq!(version("12.0.31"), Version { major: 12, minor: 0, patch: 31 });
        for not in ["", "0.4", "v0.4.0", "0.4.0-beta", "0.4.0.1", "0.-4.0", "0. 4.0", "0.4.x"] {
            assert_eq!(Version::parse(not), None, "{not:?}");
        }
    }

    const LINE: &str =
        r#"{"version":"0.4.0","headline":"Reorder kanban boards","notes":"https://oyez.sh/releases/0.4.0"}"#;

    /// A feed of `line`, "signed" with `signature`'s bytes.
    fn feed(line: &str, signature: &str) -> String {
        format!("{line}\n{}\n", encode(signature.as_bytes()))
    }

    fn encode(bytes: &[u8]) -> String {
        const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::new();
        for chunk in bytes.chunks(3) {
            let n = chunk.iter().enumerate().fold(0u32, |n, (i, &byte)| n | u32::from(byte) << (16 - 8 * i));
            for i in 0..=chunk.len() {
                out.push(ABC[(n >> (18 - 6 * i) & 63) as usize] as char);
            }
        }
        out
    }

    /// A key that verifies a line whose signature is `good`.
    fn good(_: &[u8], signature: &[u8]) -> bool {
        signature == b"good"
    }

    #[test]
    fn a_feed_that_verifies_reads_as_its_release() {
        assert_eq!(
            read(&feed(LINE, "good"), good),
            Ok(Release {
                version: version("0.4.0"),
                headline: "Reorder kanban boards".into(),
                notes: "https://oyez.sh/releases/0.4.0".into(),
            })
        );
    }

    #[test]
    fn the_signature_is_of_the_first_line_exactly() {
        let asked = std::cell::RefCell::new(Vec::new());
        let _ = read(&feed(LINE, "good"), |line, signature| {
            asked.borrow_mut().push((line.to_vec(), signature.to_vec()));
            true
        });
        assert_eq!(asked.into_inner(), vec![(LINE.as_bytes().to_vec(), b"good".to_vec())]);
    }

    #[test]
    fn a_feed_not_verified_is_refused_before_it_is_read() {
        assert_eq!(read(&feed(LINE, "forged"), good), Err(Refused::NotVerified));
        assert_eq!(read(&feed("not json", "forged"), good), Err(Refused::NotVerified), "not read, so not unreadable");
        assert_eq!(read(LINE, good), Err(Refused::NotVerified), "no signature");
        assert_eq!(read(&format!("{LINE}\nnot*base64\n"), good), Err(Refused::NotVerified));
        assert_eq!(read("", good), Err(Refused::NotVerified));
    }

    #[test]
    fn a_signed_release_oyez_cannot_read_is_refused() {
        let unreadable = [
            "not json",
            r#"{"headline":"Reorder","notes":"https://oyez.sh/releases/0.4.0"}"#,
            r#"{"version":"v0.4.0","headline":"Reorder","notes":"https://oyez.sh/releases/0.4.0"}"#,
            r#"{"version":"0.4.0","notes":"https://oyez.sh/releases/0.4.0"}"#,
            r#"{"version":"0.4.0","headline":"  ","notes":"https://oyez.sh/releases/0.4.0"}"#,
            r#"{"version":"0.4.0","headline":"Reorder"}"#,
        ];
        for line in unreadable {
            assert_eq!(read(&feed(line, "good"), good), Err(Refused::Unreadable), "{line}");
        }
    }

    #[test]
    fn a_release_linking_off_the_site_is_refused() {
        for notes in
            ["https://oyez.sh.evil.com/x", "http://oyez.sh/releases/0.4.0", "https://evil.com/?https://oyez.sh/"]
        {
            let line = format!(r#"{{"version":"0.4.0","headline":"Reorder","notes":"{notes}"}}"#);
            assert_eq!(read(&feed(&line, "good"), good), Err(Refused::LinksAway), "{notes}");
        }
    }

    #[test]
    fn a_feed_past_its_bound_is_not_read_at_all() {
        let long =
            format!(r#"{{"version":"0.4.0","headline":"{}","notes":"https://oyez.sh/r"}}"#, "a".repeat(MAX_FEED));
        let asked = std::cell::Cell::new(false);
        let verifies = |_: &[u8], _: &[u8]| {
            asked.set(true);
            true
        };
        assert_eq!(read(&feed(&long, "good"), verifies), Err(Refused::Unreadable));
        assert!(!asked.get(), "not even its signature checked");
    }

    #[test]
    fn keys_oyez_does_not_know_yet_are_ignored() {
        let line = r#"{"version":"0.4.0","headline":"Reorder","notes":"https://oyez.sh/r","minimum_macos":"14.0"}"#;
        assert_eq!(read(&feed(line, "good"), good).map(|release| release.version), Ok(version("0.4.0")));
    }

    fn checked_with(running: &str, fetched: Result<&str, &str>) -> Checked {
        checked(version(running), fetched.map(str::to_string).map_err(str::to_string), good)
    }

    #[test]
    fn a_newer_release_is_out_and_never_an_older_one() {
        let out = checked_with("0.3.2", Ok(&feed(LINE, "good")));
        assert!(matches!(&out, Checked::Out(release) if release.version == version("0.4.0")), "{out:?}");
        assert_eq!(checked_with("0.4.0", Ok(&feed(LINE, "good"))), Checked::UpToDate);
        assert_eq!(checked_with("0.5.0", Ok(&feed(LINE, "good"))), Checked::UpToDate, "an old feed replayed");
    }

    #[test]
    fn a_feed_not_reached_or_refused_is_said_as_such() {
        assert_eq!(checked_with("0.3.2", Err("offline")), Checked::Unreachable("offline".into()));
        assert_eq!(checked_with("0.3.2", Ok(&feed(LINE, "forged"))), Checked::Refused(Refused::NotVerified));
    }

    #[test]
    fn the_status_bar_says_a_check_asked_for_always_and_one_of_its_own_only_when_it_matters() {
        let out = checked_with("0.3.2", Ok(&feed(LINE, "good")));
        let refused = Checked::Refused(Refused::NotVerified);
        let offline = Checked::Unreachable("offline".into());
        for asked in [true, false] {
            assert_eq!(out.said(asked).as_deref(), Some("oyez 0.4 is out"));
            assert_eq!(refused.said(asked).as_deref(), Some("oyez\u{2019}s update feed did not verify, ignored"));
        }
        assert_eq!(Checked::UpToDate.said(true).as_deref(), Some("oyez is up to date"));
        assert_eq!(Checked::UpToDate.said(false), None);
        assert_eq!(offline.said(true).as_deref(), Some("could not check for updates: offline"));
        assert_eq!(offline.said(false), None, "tried again at the next check");
        assert_eq!(
            Checked::Refused(Refused::Unreadable).said(false).as_deref(),
            Some("oyez\u{2019}s update feed could not be read, ignored")
        );
        assert_eq!(
            Checked::Refused(Refused::LinksAway).said(false).as_deref(),
            Some("oyez\u{2019}s update feed links away from oyez.sh, ignored")
        );
    }

    #[test]
    fn a_release_out_is_said_by_its_short_version() {
        assert_eq!(out_said(version("0.4.0")), "oyez 0.4 is out");
    }

    #[test]
    fn a_version_is_said_short_when_it_can_be() {
        assert_eq!(version("0.4.0").said(), "0.4");
        assert_eq!(version("0.4.1").said(), "0.4.1");
        assert_eq!(version("1.0.0").said(), "1.0");
    }

    #[test]
    fn a_copy_homebrew_keeps_updates_with_homebrew_and_any_other_from_the_site() {
        let brew_at = |prefix: &'static str| move |path: &Path| path == Path::new(prefix).join("Caskroom/oyez");
        assert_eq!(installed(brew_at("/opt/homebrew")), Installed::Homebrew);
        assert_eq!(installed(brew_at("/usr/local")), Installed::Homebrew, "Intel's prefix");
        assert_eq!(installed(|_: &Path| false), Installed::Download);
        assert_eq!(Installed::Homebrew.update(), Update::Run("brew upgrade --cask oyez"));
        assert_eq!(Installed::Download.update(), Update::Open("https://github.com/xd4v/oyez/releases/latest"));
    }

    #[test]
    fn an_update_says_where_it_is_and_a_failed_one_says_brews_last_line() {
        assert_eq!(updating_said(version("0.4.0")), "updating oyez to 0.4");
        let output = "==> Upgrading oyez\nError: Download failed on Cask 'oyez'\n\n";
        assert_eq!(failed_said(output), "oyez could not update: Error: Download failed on Cask 'oyez'");
        assert_eq!(failed_said(""), "oyez could not update");
    }

    #[test]
    fn the_app_trusts_two_feed_keys_each_a_p256_point() {
        assert_eq!(FEED_KEYS.len(), 2, "the main key and the spare");
        for key in FEED_KEYS {
            let point = crate::base64::decode(key.as_bytes()).unwrap();
            assert_eq!((point.len(), point[0]), (65, 0x04), "an uncompressed P-256 point: {key}");
        }
        assert_ne!(FEED_KEYS[0], FEED_KEYS[1]);
    }

    #[test]
    fn a_bundles_version_is_read_from_its_info_plist() {
        let plist = "<?xml version=\"1.0\"?>\n<plist version=\"1.0\">\n<dict>\n\t<key>CFBundleName</key>\n\t<string>oyez</string>\n\t<key>CFBundleShortVersionString</key>\n\t<string>0.4.0</string>\n</dict>\n</plist>\n";
        assert_eq!(bundle_version(plist), Some(version("0.4.0")));
        assert_eq!(bundle_version("<dict><key>CFBundleName</key><string>oyez</string></dict>"), None);
        assert_eq!(bundle_version("<key>CFBundleShortVersionString</key><string>0.4</string>"), None);
    }

    #[test]
    fn after_homebrew_ran_oyez_says_whether_the_new_one_is_there() {
        assert_eq!(installed_said(version("0.4.0")), "oyez 0.4 installed, from your next launch");
        assert_eq!(not_yet_said(version("0.4.0")), "Homebrew has no oyez 0.4 yet: try again later");
    }

    #[test]
    fn settings_say_how_this_copy_updates_its_command_marked() {
        let (said, command) = Installed::Homebrew.how_it_updates();
        assert_eq!(said, "Installed with Homebrew: updates run brew upgrade --cask oyez. Your agents keep working.");
        assert_eq!(&said[command.unwrap()], "brew upgrade --cask oyez", "shown as a command");
        let (said, command) = Installed::Download.how_it_updates();
        assert_eq!(said, "Downloaded: updates open the latest release on GitHub. Your agents keep working.");
        assert_eq!(command, None);
    }

    #[test]
    fn versions_compare_as_numbers() {
        assert!(version("0.10.0") > version("0.9.9"));
        assert!(version("1.0.0") > version("0.99.0"));
        assert!(version("0.4.1") > version("0.4.0"));
    }
}

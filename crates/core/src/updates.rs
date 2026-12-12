//! Telling you of a new oyez (`docs/plans/app-updates.md`): the signed feed on `oyez.sh` read,
//! checked and compared with the running version, and what the status bar says of it. Pure: the
//! app fetches the feed, checks its signature with the system, and runs Homebrew.

use std::fmt;
use std::path::Path;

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
            Checked::Out(release) => Some(format!("oyez {} is out", release.version.said())),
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

/// Where Homebrew keeps oyez's cask, on Apple silicon and on Intel.
const CASKROOMS: [&str; 2] = ["/opt/homebrew/Caskroom/oyez", "/usr/local/Caskroom/oyez"];

impl Installed {
    pub fn update(self) -> Update {
        match self {
            Installed::Homebrew => Update::Run("brew upgrade --cask oyez"),
            Installed::Download => Update::Open("https://github.com/xd4v/oyez/releases/latest"),
        }
    }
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
    fn versions_compare_as_numbers() {
        assert!(version("0.10.0") > version("0.9.9"));
        assert!(version("1.0.0") > version("0.99.0"));
        assert!(version("0.4.1") > version("0.4.0"));
    }
}

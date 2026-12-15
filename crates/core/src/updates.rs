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
    /// What a user would feel, at most 140 characters: the banner's line, and its title on the
    /// card of what an update brings.
    pub headline: String,
    /// Its page on the site, always under `SITE`.
    pub notes: String,
    /// The releases before it, newest first, as many as `EARLIER`: what an update brings to a
    /// copy older than the one before (`oyez-update-hover`).
    pub earlier: Vec<Earlier>,
    /// Its DMG, which a copy without Homebrew installs itself; `None` from a feed before it.
    pub dmg: Option<Dmg>,
}

/// A release's DMG, as the signed feed names it: always on `DOWNLOADS`, and its SHA-256.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dmg {
    pub url: String,
    pub sha256: String,
}

/// Where every DMG the feed names must be: the releases of oyez's own repository on GitHub.
pub const DOWNLOADS: &str = "https://github.com/xd4v/oyez/releases/download/";

/// A release out and its DMG's SHA-256, as GitHub serves it: what a development build and a test
/// try an update against, end to end (v0.1.1).
pub const TRY_WITH: (&str, &str) = ("0.1.1", "b4859a3fe09f1faac56a6c9f8aa77a56362166f141a4a04ad34d6c8b8649feb5");

impl Dmg {
    /// The DMG of the release `version`, on GitHub, with its `sha256`.
    pub fn of(version: &str, sha256: &str) -> Dmg {
        Dmg { url: format!("{DOWNLOADS}v{version}/oyez.dmg"), sha256: sha256.into() }
    }
}

/// A release before the latest, as the feed lists it: its notes are its version's page under
/// `NOTES`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Earlier {
    pub version: Version,
    pub headline: String,
}

/// The most earlier releases the feed lists, and a copy reads.
pub const EARLIER: usize = 20;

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
    let fetched = https(FEED, running, 20, MAX_FEED as u64, &[])?;
    String::from_utf8(fetched).map_err(|_| say!("the feed is not text"))
}

/// Asks the system's `curl` for `url` as oyez always does: HTTPS only, redirects too, as
/// `oyez/<running>`, within `seconds` and `bytes`; `more` are further arguments (`--output`).
pub(crate) fn https(url: &str, running: &str, seconds: u64, bytes: u64, more: &[&str]) -> Result<Vec<u8>, String> {
    let (seconds, bytes, agent) = (seconds.to_string(), bytes.to_string(), format!("oyez/{running}"));
    let asked = ["--proto", "=https", "--proto-redir", "=https", "--max-time", &seconds, "--max-filesize", &bytes];
    crate::process::curl(&[&asked[..], &["--user-agent", &agent], more, &[url]].concat())
}

/// Runs Homebrew's `brew` command (`Update::Run`) in `login_shell` (`machine::login_shell`), never
/// prompting, its tap refreshed first so a release just out is seen; `Err` is what the status bar
/// says. Never quits oyez: the cask has no `uninstall quit:`.
pub fn upgrade(login_shell: &[String], brew: &str) -> Result<(), String> {
    let (shell, given) = login_shell
        .split_first()
        .ok_or_else(|| say!("oyez could not update itself: this Mac has no shell to run Homebrew in."))?;
    let mut command = Command::new(shell);
    command.args(given).arg(brew).env("HOMEBREW_AUTO_UPDATE_SECS", "0").env("HOMEBREW_NO_ENV_HINTS", "1");
    match crate::process::output_within_group(command, UPGRADE_TIMEOUT) {
        Ok(Some(ran)) if ran.status.success() => Ok(()),
        Ok(Some(ran)) => {
            let mut said = String::from_utf8_lossy(&ran.stdout).into_owned();
            said.push_str(&String::from_utf8_lossy(&ran.stderr));
            Err(failed_said(&said))
        }
        Ok(None) => Err(say!("oyez could not update itself: Homebrew took more than 10 minutes.")),
        Err(e) => {
            let name = crate::words::named(Path::new(shell));
            Err(say!("oyez could not update itself: {name} would not start ({}).", crate::words::disk(&e)))
        }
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
    /// nothing but a release out: a feed not reached is tried again later, and one oyez ignores
    /// (not verified, unreadable, linking away) is nothing yours to do.
    pub fn said(&self, asked: bool) -> Option<String> {
        if let Checked::Out(release) = self {
            return Some(out_said(release.version));
        }
        if !asked {
            return None;
        }
        Some(match self {
            Checked::Out(_) | Checked::UpToDate => say!("oyez is up to date"),
            Checked::Unreachable(why) if crate::sync::is_offline(why) => {
                say!("oyez could not look for updates: this Mac seems offline.")
            }
            Checked::Unreachable(_) => say!("oyez could not look for updates: try again later."),
            Checked::Refused(Refused::NotVerified) => {
                say!("oyez\u{2019}s update feed did not verify, so oyez ignored it: try again later.")
            }
            Checked::Refused(Refused::Unreadable) => {
                say!("oyez\u{2019}s update feed could not be read, so oyez ignored it: try again later.")
            }
            Checked::Refused(Refused::LinksAway) => {
                say!("oyez\u{2019}s update feed links away from oyez.sh, so oyez ignored it.")
            }
        })
    }
}

/// How this copy of oyez came, so how it updates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Installed {
    /// `brew install --cask oyez`: its folder in the `Caskroom` of the Homebrew whose `brew` this is.
    Homebrew { brew: &'static str },
    /// The DMG, or anything else. With Homebrew on this Mac (its `brew`), its next update moves it
    /// to Homebrew; without, oyez updates it itself.
    Download { brew: Option<&'static str> },
}

/// What *update* does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Update {
    /// Runs this, in the login shell, and never quits oyez.
    Run(String),
    /// oyez installs the release's DMG itself (`core::install`), or, when it cannot, opens `LATEST`.
    Itself,
}

/// The latest release's page: where a copy that cannot update itself sends you, never the site,
/// so a site taken over cannot reach what oyez points you at.
pub const LATEST: &str = "https://github.com/xd4v/oyez/releases/latest";

/// How this copy came, from whether a path `exists`.
pub fn installed(exists: impl Fn(&Path) -> bool) -> Installed {
    if let Some((_, brew)) = HOMEBREWS.iter().find(|(caskroom, _)| exists(Path::new(caskroom))) {
        return Installed::Homebrew { brew };
    }
    Installed::Download { brew: HOMEBREWS.iter().map(|(_, brew)| *brew).find(|brew| exists(Path::new(brew))) }
}

/// What updates a copy Homebrew keeps: `brew` and this, as Settings shows it.
const UPGRADE: &str = "upgrade --cask oyez";

/// What moves a download to Homebrew: the same app at the same path (its identifier, so its
/// settings, permissions and agents' hooks, kept), from then on Homebrew's.
const BREW_ADOPT: &str = "install --cask --force oyez-sh/tap/oyez";

/// Where Homebrew keeps oyez's cask, and its `brew`, on Apple silicon and on Intel: the prefixes
/// Homebrew supports, so a `brew` run by its path, whatever the login shell's `PATH` holds.
const HOMEBREWS: [(&str, &str); 2] =
    [("/opt/homebrew/Caskroom/oyez", "/opt/homebrew/bin/brew"), ("/usr/local/Caskroom/oyez", "/usr/local/bin/brew")];

impl Installed {
    /// What Settings › General says of how this copy updates, and where in it a command is, to
    /// show as one.
    pub fn how_it_updates(self) -> (String, Option<std::ops::Range<usize>>) {
        const KEEP: &str = "Your agents keep working.";
        let upgrade = format!("brew {UPGRADE}");
        let marked = |said: String| {
            let at = said.find(&upgrade).map(|start| start..start + upgrade.len());
            (said, at)
        };
        match self {
            Installed::Homebrew { .. } => marked(format!("Installed with Homebrew: updates run {upgrade}. {KEEP}")),
            Installed::Download { brew: Some(_) } => {
                marked(format!("Downloaded: the next update moves it to Homebrew, then updates run {upgrade}. {KEEP}"))
            }
            Installed::Download { brew: None } => {
                (format!("Downloaded: oyez updates itself, from its release on GitHub. {KEEP}"), None)
            }
        }
    }

    pub fn update(self) -> Update {
        match self {
            Installed::Homebrew { brew } => Update::Run(format!("{brew} {UPGRADE}")),
            Installed::Download { brew: Some(brew) } => Update::Run(format!("{brew} {BREW_ADOPT}")),
            Installed::Download { brew: None } => Update::Itself,
        }
    }
}

/// The status bar when a newer release is out, before its *update*.
pub fn out_said(version: Version) -> String {
    format!("oyez {} is out", version.said())
}

/// Where each release's notes are on the site: a page of its docs, and the list of them all.
pub const NOTES: &str = "https://oyez.sh/docs/releases/";

/// What an update brings to a copy (`oyez-update-hover`): each release above it, newest first,
/// and whether there are more before them than the feed lists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Brings {
    pub rows: Vec<Brought>,
    /// The copy is older than every release listed: the list ends with `earlier releases`.
    pub more: bool,
}

/// A release an update brings: its version, its headline and its notes' page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Brought {
    pub version: Version,
    pub headline: String,
    pub notes: String,
}

/// What `release`, out, brings to the `running` copy.
pub fn brings(running: Version, release: &Release) -> Brings {
    let mut earlier: Vec<&Earlier> =
        release.earlier.iter().filter(|listed| listed.version > running && listed.version < release.version).collect();
    earlier.sort_by_key(|listed| std::cmp::Reverse(listed.version));
    earlier.dedup_by_key(|listed| listed.version);
    let latest = Brought { version: release.version, headline: release.headline.clone(), notes: release.notes.clone() };
    let rows = std::iter::once(latest).chain(earlier.into_iter().map(|listed| Brought {
        version: listed.version,
        headline: listed.headline.clone(),
        notes: format!("{NOTES}{}", listed.version),
    }));
    // A full list that starts above this copy may have left out what it brings: one not full is
    // every release there has been.
    let oldest = release.earlier.iter().map(|listed| listed.version).min();
    let more = release.earlier.len() >= EARLIER && oldest.is_some_and(|oldest| running < oldest);
    Brings { rows: rows.collect(), more }
}

/// What the card says above what an update brings.
pub fn since_said(running: Version) -> String {
    format!("new since your {running}")
}

/// The status bar while Homebrew updates oyez.
pub fn updating_said(to: Version) -> String {
    format!("updating oyez to {}", to.said())
}

/// The status bar when Homebrew could not: said, what it printed behind copy output.
pub fn failed_said(output: &str) -> String {
    let said = crate::words::Trouble::new(say!("oyez could not update itself: Homebrew said no."));
    said.printed(output.trim_end()).to_string()
}

/// The version in a bundle's `Info.plist`, as written: what is on disk now, whatever runs.
pub fn bundle_version(plist: &str) -> Option<Version> {
    let (_, after) = plist.split_once("<key>CFBundleShortVersionString</key>")?;
    let value = after.trim_start().strip_prefix("<string>")?.split_once("</string>")?.0;
    Version::parse(value.trim())
}

/// The status bar once Homebrew put the new oyez in place, before its *restart*.
pub fn installed_said(version: Version) -> String {
    format!("oyez {} installed", version.said())
}

/// What restarting would stop, when something works: `2 agents working · 1 hook running`.
/// Agents only waiting lose nothing (they come back waiting), so are not said.
pub fn restart_asks_said(counts: crate::live::Counts) -> String {
    crate::live::Counts { waiting: 0, ..counts }.line()
}

/// The notices of everything a bundle ships, in its `Contents/Resources/` (`xtask::licences`
/// writes them, About opens them).
pub const LICENCES_FILE: &str = "licences.txt";

/// The app bundle the executable at `exe` runs in (`<app>.app/Contents/MacOS/<exe>`); `None`
/// outside one (`cargo run`).
pub fn bundle_of(exe: &Path) -> Option<&Path> {
    let macos = exe.parent().filter(|dir| dir.file_name().is_some_and(|name| name == "MacOS"))?;
    let contents = macos.parent().filter(|dir| dir.file_name().is_some_and(|name| name == "Contents"))?;
    contents.parent().filter(|app| app.extension().is_some_and(|extension| extension == "app"))
}

/// Runs `command` once the pipe to the returned process's stdin closes: when the app holding its
/// end exits, the system closing it, with nothing polled. A process of its own group, so what ends
/// the app's (a hangup to it) leaves it be.
pub fn when_gone(command: &[&str]) -> std::io::Result<std::process::Child> {
    use std::os::unix::process::CommandExt;
    use std::process::Stdio;
    Command::new("/bin/sh")
        .args(["-c", "read -r _; exec \"$@\"", "oyez-restart"])
        .args(command)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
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
    let dmg = match release.get("dmg") {
        Some(dmg) => {
            let text = |key: &str| dmg.get(key).and_then(Json::as_str).map(str::trim);
            if text("url").is_some_and(|url| !url.starts_with(DOWNLOADS)) {
                return Err(Refused::LinksAway);
            }
            // Forgiving: one it cannot read is left out, and the release is updated from its page.
            let sha256 = text("sha256").filter(|sum| sum.len() == 64 && sum.bytes().all(|b| b.is_ascii_hexdigit()));
            text("url").zip(sha256).map(|(url, sha256)| Dmg { url: url.into(), sha256: sha256.to_ascii_lowercase() })
        }
        None => None,
    };
    // Forgiving: an earlier release it cannot read is left out, and the latest still read.
    let earlier = release.get("earlier").and_then(Json::as_array).unwrap_or_default();
    let earlier = earlier.iter().filter_map(|listed| {
        let text = |key: &str| listed.get(key).and_then(Json::as_str).map(str::trim).filter(|text| !text.is_empty());
        Some(Earlier { version: text("version").and_then(Version::parse)?, headline: text("headline")?.to_string() })
    });
    Ok(Release {
        version,
        headline: headline.to_string(),
        notes: notes.to_string(),
        earlier: earlier.take(EARLIER).collect(),
        dmg,
    })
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
                earlier: vec![],
                dmg: None,
            })
        );
    }

    const SUM: &str = "b4859a3fe09f1faac56a6c9f8aa77a56362166f141a4a04ad34d6c8b8649feb5";

    /// `LINE` naming a DMG at `url` with `sha256`.
    fn with_dmg(url: &str, sha256: &str) -> String {
        LINE.replace('}', &format!(r#","dmg":{{"url":"{url}","sha256":"{sha256}"}}}}"#))
    }

    #[test]
    fn a_release_names_its_dmg_on_github_with_its_sha256() {
        let url = "https://github.com/xd4v/oyez/releases/download/v0.4.0/oyez.dmg";
        let release = read(&feed(&with_dmg(url, SUM), "good"), good).unwrap();
        assert_eq!(release.dmg, Some(Dmg { url: url.into(), sha256: SUM.into() }));
    }

    #[test]
    fn a_dmg_anywhere_but_oyezs_releases_on_github_refuses_the_feed() {
        for url in [
            "https://github.com/someone/oyez/releases/download/v0.4.0/oyez.dmg",
            "http://github.com/xd4v/oyez/releases/download/v0.4.0/oyez.dmg",
            "https://evil.com/?https://github.com/xd4v/oyez/releases/download/",
        ] {
            assert_eq!(read(&feed(&with_dmg(url, SUM), "good"), good), Err(Refused::LinksAway), "{url}");
        }
    }

    #[test]
    fn a_dmg_oyez_cannot_read_is_left_out_and_the_release_read() {
        let url = "https://github.com/xd4v/oyez/releases/download/v0.4.0/oyez.dmg";
        for sum in ["", "b4859a3f", &SUM.replace('b', "z"), &format!("{SUM}00")] {
            let release = read(&feed(&with_dmg(url, sum), "good"), good).unwrap();
            assert_eq!(release.dmg, None, "{sum:?}: updated from its page instead");
        }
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

    fn earlier(listed: &[(&str, &str)]) -> Vec<Earlier> {
        listed.iter().map(|&(at, headline)| Earlier { version: version(at), headline: headline.into() }).collect()
    }

    #[test]
    fn the_releases_before_the_latest_are_read_beside_it() {
        let line = r#"{"version":"0.4.0","headline":"Reorder","notes":"https://oyez.sh/r","earlier":[{"version":"0.3.0","headline":"Agents keep working"},{"version":"0.2.0","headline":"Reorder your boards"}]}"#;
        let release = read(&feed(line, "good"), good).unwrap();
        assert_eq!(release.earlier, earlier(&[("0.3.0", "Agents keep working"), ("0.2.0", "Reorder your boards")]));
        assert_eq!(read(&feed(LINE, "good"), good).unwrap().earlier, [], "a feed from before them");
    }

    #[test]
    fn an_earlier_release_oyez_cannot_read_is_left_out_and_the_rest_read() {
        let line = r#"{"version":"0.4.0","headline":"Reorder","notes":"https://oyez.sh/r","earlier":[{"version":"v0.3.0","headline":"Bad version"},{"version":"0.2.1","headline":" "},{"headline":"No version"},"text",{"version":"0.2.0","headline":" Reorder your boards "}]}"#;
        let release = read(&feed(line, "good"), good).unwrap();
        assert_eq!(release.earlier, earlier(&[("0.2.0", "Reorder your boards")]));
        let not_a_list = r#"{"version":"0.4.0","headline":"Reorder","notes":"https://oyez.sh/r","earlier":"0.3.0"}"#;
        assert_eq!(read(&feed(not_a_list, "good"), good).map(|release| release.earlier), Ok(vec![]));
    }

    #[test]
    fn at_most_twenty_earlier_releases_are_read() {
        let listed: Vec<String> =
            (0..30).rev().map(|patch| format!(r#"{{"version":"0.3.{patch}","headline":"Fix {patch}"}}"#)).collect();
        let line = format!(
            r#"{{"version":"0.4.0","headline":"Reorder","notes":"https://oyez.sh/r","earlier":[{}]}}"#,
            listed.join(",")
        );
        let release = read(&feed(&line, "good"), good).unwrap();
        assert_eq!(release.earlier.len(), EARLIER);
        assert_eq!(release.earlier[0].version, version("0.3.29"), "the newest kept");
    }

    fn out(latest: &str, listed: &[&str]) -> Release {
        Release {
            version: version(latest),
            headline: format!("What {latest} brings"),
            notes: format!("https://oyez.sh/docs/releases/{latest}"),
            earlier: listed
                .iter()
                .map(|&at| Earlier { version: version(at), headline: format!("What {at} brings") })
                .collect(),
            dmg: None,
        }
    }

    fn versions(brings: &Brings) -> Vec<String> {
        brings.rows.iter().map(|row| row.version.to_string()).collect()
    }

    #[test]
    fn an_update_brings_the_latest_and_each_release_above_yours_newest_first() {
        let brings = brings(version("0.1.0"), &out("0.4.0", &["0.3.0", "0.2.0", "0.1.0"]));
        assert_eq!(versions(&brings), ["0.4.0", "0.3.0", "0.2.0"]);
        assert_eq!(brings.rows[0].headline, "What 0.4.0 brings");
        assert_eq!(brings.rows[1].headline, "What 0.3.0 brings");
        assert!(!brings.more, "0.1.0 is listed: nothing before it to bring");
        assert_eq!(versions(&super::brings(version("0.3.0"), &out("0.4.0", &["0.3.0", "0.2.0"]))), ["0.4.0"]);
    }

    #[test]
    fn each_row_opens_its_notes_the_latest_where_the_feed_says() {
        let mut release = out("0.4.0", &["0.3.0"]);
        release.notes = "https://oyez.sh/docs/releases/0.4.0#what".into();
        let brings = brings(version("0.2.0"), &release);
        assert_eq!(brings.rows[0].notes, "https://oyez.sh/docs/releases/0.4.0#what");
        assert_eq!(brings.rows[1].notes, "https://oyez.sh/docs/releases/0.3.0");
        assert!(NOTES.starts_with(SITE));
    }

    #[test]
    fn earlier_releases_out_of_order_or_twice_are_listed_once_newest_first() {
        let brings = brings(version("0.1.0"), &out("0.4.0", &["0.2.0", "0.3.1", "0.4.0", "0.5.0", "0.2.0", "0.3.0"]));
        assert_eq!(versions(&brings), ["0.4.0", "0.3.1", "0.3.0", "0.2.0"], "none at or above the latest");
    }

    #[test]
    fn a_copy_older_than_every_release_listed_ends_with_the_earlier_ones() {
        let twenty: Vec<String> = (1..=EARLIER).rev().map(|patch| format!("0.3.{patch}")).collect();
        let twenty: Vec<&str> = twenty.iter().map(String::as_str).collect();
        let full = out("0.4.0", &twenty);
        let brings = brings(version("0.2.0"), &full);
        assert_eq!(brings.rows.len(), EARLIER + 1);
        assert!(brings.more, "0.3.0 and any before it are not listed");
        assert!(!super::brings(version("0.3.1"), &full).more, "the one after it is listed");
        assert!(!super::brings(version("0.0.1"), &out("0.4.0", &twenty[..3])).more, "a list not full is every release");
    }

    #[test]
    fn the_card_says_what_it_is_new_since() {
        assert_eq!(since_said(version("0.1.0")), "new since your 0.1.0");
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
        for asked in [true, false] {
            assert_eq!(out.said(asked).as_deref(), Some("oyez 0.4 is out"));
        }
        assert_eq!(Checked::UpToDate.said(true).as_deref(), Some("oyez is up to date"));
        assert_eq!(Checked::UpToDate.said(false), None);
        // A feed oyez ignores, or does not reach, is nothing yours to do: said only when asked.
        let offline = Checked::Unreachable("curl: (6) Could not resolve host: oyez.sh".into());
        assert_eq!(offline.said(true).as_deref(), Some("oyez could not look for updates: this Mac seems offline."));
        assert_eq!(offline.said(false), None, "tried again at the next check");
        let other = Checked::Unreachable("curl: (22) The requested URL returned error: 500".into());
        assert_eq!(other.said(true).as_deref(), Some("oyez could not look for updates: try again later."));
        let refused = [Refused::NotVerified, Refused::Unreadable, Refused::LinksAway];
        for refused in refused.map(Checked::Refused) {
            assert_eq!(refused.said(false), None, "{refused:?}: ignored, and said only when asked");
        }
        assert_eq!(
            Checked::Refused(Refused::NotVerified).said(true).as_deref(),
            Some("oyez\u{2019}s update feed did not verify, so oyez ignored it: try again later.")
        );
        assert_eq!(
            Checked::Refused(Refused::Unreadable).said(true).as_deref(),
            Some("oyez\u{2019}s update feed could not be read, so oyez ignored it: try again later.")
        );
        assert_eq!(
            Checked::Refused(Refused::LinksAway).said(true).as_deref(),
            Some("oyez\u{2019}s update feed links away from oyez.sh, so oyez ignored it.")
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

    /// Whether a path is one of `there`.
    fn there(there: &'static [&'static str]) -> impl Fn(&Path) -> bool {
        move |path: &Path| there.iter().any(|there| path == Path::new(there))
    }

    #[test]
    fn a_copy_homebrew_keeps_updates_with_its_homebrew() {
        let cask = there(&["/opt/homebrew/Caskroom/oyez", "/opt/homebrew/bin/brew"]);
        assert_eq!(installed(cask), Installed::Homebrew { brew: "/opt/homebrew/bin/brew" });
        let intel = there(&["/usr/local/Caskroom/oyez", "/usr/local/bin/brew"]);
        assert_eq!(installed(intel), Installed::Homebrew { brew: "/usr/local/bin/brew" }, "Intel's prefix");
        let upgrade = Installed::Homebrew { brew: "/opt/homebrew/bin/brew" }.update();
        assert_eq!(
            upgrade,
            Update::Run("/opt/homebrew/bin/brew upgrade --cask oyez".into()),
            "that brew, whatever PATH"
        );
    }

    #[test]
    fn a_download_on_a_mac_with_homebrew_updates_by_moving_to_homebrew() {
        let brew = there(&["/opt/homebrew/bin/brew"]);
        assert_eq!(installed(brew), Installed::Download { brew: Some("/opt/homebrew/bin/brew") });
        let intel = there(&["/usr/local/bin/brew"]);
        assert_eq!(installed(intel), Installed::Download { brew: Some("/usr/local/bin/brew") });
        let update = Installed::Download { brew: Some("/usr/local/bin/brew") }.update();
        assert_eq!(
            update,
            Update::Run("/usr/local/bin/brew install --cask --force oyez-sh/tap/oyez".into()),
            "the same app at the same path, from then on Homebrew's"
        );
    }

    #[test]
    fn a_download_on_a_mac_without_homebrew_updates_itself() {
        assert_eq!(installed(|_: &Path| false), Installed::Download { brew: None });
        assert_eq!(Installed::Download { brew: None }.update(), Update::Itself);
        assert!(LATEST.starts_with("https://github.com/xd4v/oyez/releases/"), "what it opens when it cannot");
    }

    #[test]
    fn an_update_says_where_it_is_and_a_failed_one_says_brews_last_line() {
        assert_eq!(updating_said(version("0.4.0")), "updating oyez to 0.4");
        let output = "==> Upgrading oyez\nError: Download failed on Cask 'oyez'\n\n";
        let said = crate::words::Trouble::read(&failed_said(output));
        assert_eq!(said.words, "oyez could not update itself: Homebrew said no.");
        assert_eq!(said.output.as_deref(), Some("==> Upgrading oyez\nError: Download failed on Cask 'oyez'"));
        assert_eq!(failed_said(""), "oyez could not update itself: Homebrew said no.");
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
        assert_eq!(installed_said(version("0.4.0")), "oyez 0.4 installed");
        assert_eq!(not_yet_said(version("0.4.0")), "Homebrew has no oyez 0.4 yet: try again later");
    }

    #[test]
    fn settings_say_how_this_copy_updates_its_command_marked() {
        let (said, command) = Installed::Homebrew { brew: "/opt/homebrew/bin/brew" }.how_it_updates();
        assert_eq!(said, "Installed with Homebrew: updates run brew upgrade --cask oyez. Your agents keep working.");
        assert_eq!(&said[command.unwrap()], "brew upgrade --cask oyez", "shown as a command");
        let (said, command) = Installed::Download { brew: Some("/opt/homebrew/bin/brew") }.how_it_updates();
        assert_eq!(
            said,
            "Downloaded: the next update moves it to Homebrew, then updates run brew upgrade --cask oyez. Your agents \
             keep working."
        );
        assert_eq!(&said[command.unwrap()], "brew upgrade --cask oyez");
        let (said, command) = Installed::Download { brew: None }.how_it_updates();
        assert_eq!(said, "Downloaded: oyez updates itself, from its release on GitHub. Your agents keep working.");
        assert_eq!(command, None);
    }

    #[test]
    fn restarting_with_something_working_says_what_it_would_stop() {
        let counts = |working, waiting, hooks| crate::live::Counts { working, waiting, hooks };
        assert_eq!(restart_asks_said(counts(2, 0, 0)), "2 agents working");
        assert_eq!(
            restart_asks_said(counts(1, 3, 1)),
            "1 agent working \u{b7} 1 hook running",
            "waiting loses nothing"
        );
    }

    #[test]
    fn the_app_a_copy_runs_from_is_the_bundle_around_its_executable() {
        let exe = Path::new("/Applications/oyez.app/Contents/MacOS/oyez-app");
        assert_eq!(bundle_of(exe), Some(Path::new("/Applications/oyez.app")));
        assert_eq!(bundle_of(Path::new("/Users/d/oyez/target/debug/oyez-app")), None, "cargo run: no bundle");
        assert_eq!(bundle_of(Path::new("oyez-app")), None);
    }

    #[test]
    fn versions_compare_as_numbers() {
        assert!(version("0.10.0") > version("0.9.9"));
        assert!(version("1.0.0") > version("0.99.0"));
        assert!(version("0.4.1") > version("0.4.0"));
    }
}

//! `cargo xtask release`: oyez for every Mac (`docs/plans/signing-and-release.md`). One universal
//! binary each for the app and `oyez`, the bundle signed with the Developer ID and the hardened
//! runtime, notarized by Apple and stapled, then a DMG signed, notarized and stapled in its turn.
//! Apple's own tools do the work (`codesign`, `notarytool`, `stapler`, `hdiutil`, `lipo`); what
//! they say is read here.

use std::path::{Path, PathBuf};
use std::process::Command;

use oyez_core::json::Json;
use oyez_core::updates::{Earlier, Version};

use crate::bundle::Signing;

/// The release's bundle identifier, from `oyez.sh`, for good: settings, permissions and the cask
/// all hang on it. The app's own, so the two never differ: only a release checks for updates.
pub const IDENTIFIER: &str = oyez_core::updates::RELEASE_IDENTIFIER;
/// Apple silicon and Intel, joined into one binary each.
pub const TARGETS: [&str; 2] = ["aarch64-apple-darwin", "x86_64-apple-darwin"];
/// What `xcrun notarytool store-credentials` saved the notarization key as, once.
pub const NOTARY_PROFILE: &str = "oyez";
/// Where releases are published: the DMG on GitHub Releases, the cask in the tap.
pub const REPO: &str = "xd4v/oyez";
pub const TAP: &str = "oyez-sh/homebrew-tap";

/// The DMG's file name, the same for every version (the version is in the release's tag), so
/// `releases/latest/download/oyez.dmg` always serves the newest.
pub const DMG: &str = "oyez.dmg";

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
    // The app's own reading of a version, so a release is never one its update check cannot read.
    match Version::parse(version) {
        None => Err(format!("version {version} is not major.minor.patch")),
        Some(Version { major: 0, minor: 0, patch: 0 }) => {
            Err("version 0.0.0 is the unreleased one: set the release's in the workspace's Cargo.toml".into())
        }
        Some(_) => Ok(()),
    }
}

/// Writes `version`'s samples into `crates/core/tests/from/<version>/` under `root`, with this
/// version's own code (`docs/RELEASING.md`, Upgrades): once, never over a release's that is
/// there; made beside it first, so a failure leaves nothing half written.
pub fn write_samples(root: &Path, version: &str) -> Result<PathBuf, String> {
    let from = root.join("crates/core/tests/from");
    let folder = from.join(version);
    if folder.exists() {
        return Err(format!("{version}'s samples are there already: a release's are never written over"));
    }
    let making = from.join(format!(".{version}-making"));
    let _ = std::fs::remove_dir_all(&making);
    let made = oyez_core::samples::write(&making)
        .and_then(|()| std::fs::rename(&making, &folder).map_err(|e| format!("{}: {e}", folder.display())));
    if made.is_err() {
        let _ = std::fs::remove_dir_all(&making);
    }
    made.map(|()| folder)
}

/// The note beside a DMG made whole (every step passed), in its folder.
pub const MADE: &str = "made.txt";

/// What the note says of the DMG: the commit and version it was made from, and its SHA-256.
pub fn made_note(commit: &str, version: &str, sha256: &str) -> String {
    format!("commit {commit}\nversion {version}\nsha256 {sha256}\n")
}

/// The DMG's SHA-256, if `note` says it was made from `commit` as `version`: one the review made
/// is published as it is, never made and notarized again.
pub fn made_from(note: &str, commit: &str, version: &str) -> Option<String> {
    let said = |key: &str| note.lines().find_map(|line| line.strip_prefix(key)?.strip_prefix(' '));
    let sha256 = said("sha256").filter(|sum| !sum.is_empty())?;
    (said("commit") == Some(commit) && said("version") == Some(version)).then(|| sha256.to_string())
}

/// Whether `version`'s samples are in, so the next version has what it wrote to read.
pub fn samples_written(root: &Path, version: &str) -> Result<(), String> {
    let folder = root.join("crates/core/tests/from").join(version);
    folder.join("app/settings.json").is_file().then_some(()).ok_or_else(|| {
        format!("{version}'s samples are not in {}: cargo xtask release --samples, then commit them", folder.display())
    })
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

/// A version's entry in `CHANGELOG.md`: its headline (the first line under its heading, what the
/// what's-new banner says) and the rest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub headline: String,
    pub body: String,
    /// The date its heading gives, after its version (`## 0.4.0 · 2026-12-20`).
    pub date: Option<String>,
}

/// The longest headline, in characters (decisions.md §14, `oyez-update-hover`).
pub const MAX_HEADLINE: usize = 140;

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
    let Some(headline) = headline(lines.next().unwrap_or("")) else {
        return Err(format!(
            "CHANGELOG.md's {version} has no headline: one line under its heading, a change a user would feel"
        ));
    };
    let length = headline.chars().count();
    if length > MAX_HEADLINE {
        return Err(format!(
            "CHANGELOG.md's {version} headline is {length} characters: at most {MAX_HEADLINE}, what the update card shows"
        ));
    }
    let body: Vec<&str> = lines.take_while(|line| !line.starts_with("## ")).collect();
    let date = heading.split_once('·').map(|(_, date)| date.trim().to_string()).filter(|date| !date.is_empty());
    Ok(Entry { headline: headline.to_string(), body: body.join("\n").trim().to_string(), date })
}

/// The headline an entry's first line under its heading gives: a line of words, not a list item
/// or a heading.
fn headline(line: &str) -> Option<&str> {
    let line = line.trim();
    (!line.is_empty() && !line.starts_with(['-', '*', '#'])).then_some(line)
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

/// Where each release's notes are on the site: a page of its docs (`oyez-site`,
/// `src/content/docs/releases/`), under the only address the app follows a link to.
pub const NOTES: &str = oyez_core::updates::NOTES;
/// The site's repository, which the feed and the notes go to, last.
pub const SITE_REPO: &str = "xd4v/oyez-site";
/// The feed's private key, in the login keychain (`docs/plans/app-updates.md`).
pub const FEED_KEY: &str = "oyez feed key";

/// The entries of `changelog` after its top one, newest first, as many as the feed lists: each
/// with a version and a headline, the others left out.
pub fn changelog_earlier(changelog: &str) -> Vec<Earlier> {
    let mut lines = changelog.lines().peekable();
    let mut entries = Vec::new();
    while let Some(line) = lines.next() {
        let Some(heading) = line.strip_prefix("## ") else { continue };
        let version = heading.split_whitespace().next().and_then(Version::parse);
        let said = lines.peek().copied().and_then(headline);
        entries.push(version.zip(said).map(|(version, said)| Earlier { version, headline: said.to_string() }));
    }
    entries.into_iter().skip(1).flatten().take(oyez_core::updates::EARLIER).collect()
}

/// The SHA-256 GitHub says of the release's DMG, from `gh release view`'s lines (`name\tdigest`,
/// the digest `sha256:<hex>`): what the feed names is what GitHub serves.
pub fn served_sha256(said: &str) -> Option<String> {
    let digest = said.lines().find_map(|line| line.strip_prefix(DMG)?.strip_prefix('\t'))?;
    let hex = digest.strip_prefix("sha256:")?;
    (hex.len() == 64 && hex.bytes().all(|byte| byte.is_ascii_hexdigit())).then(|| hex.to_ascii_lowercase())
}

/// The feed's first line, what its signature covers: the release as the app reads it.
pub fn feed_line(version: &str, headline: &str, earlier: &[Earlier], sha256: &str) -> String {
    let notes = format!("{NOTES}{version}");
    let dmg = format!("{}v{version}/{DMG}", oyez_core::updates::DOWNLOADS);
    let earlier = earlier.iter().map(|listed| {
        Json::object([("version", Json::str(listed.version.to_string())), ("headline", Json::str(&listed.headline))])
    });
    Json::object([
        ("version", Json::str(version)),
        ("headline", Json::str(headline)),
        ("notes", Json::str(notes)),
        ("earlier", Json::Array(earlier.collect())),
        ("dmg", Json::object([("url", Json::str(dmg)), ("sha256", Json::str(sha256))])),
    ])
    .to_string()
}

/// A feed key's public half (an uncompressed P-256 point, base64, as the app holds it) as the PEM
/// `openssl` verifies with.
pub fn public_key_pem(point: &str) -> Option<String> {
    // SubjectPublicKeyInfo: id-ecPublicKey, prime256v1, then the point as a bit string.
    const PREFIX: [u8; 26] = [
        0x30, 0x59, 0x30, 0x13, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01, 0x06, 0x08, 0x2a, 0x86, 0x48,
        0xce, 0x3d, 0x03, 0x01, 0x07, 0x03, 0x42, 0x00,
    ];
    let point = oyez_core::base64::decode(point.as_bytes()).filter(|point| point.len() == 65 && point[0] == 4)?;
    let der = [PREFIX.as_slice(), &point].concat();
    let body = oyez_core::base64::encode(&der);
    let lines: Vec<&str> =
        body.as_bytes().chunks(64).map(|line| std::str::from_utf8(line).unwrap_or_default()).collect();
    Some(format!("-----BEGIN PUBLIC KEY-----\n{}\n-----END PUBLIC KEY-----\n", lines.join("\n")))
}

/// The docs' bounds on a page's description, in characters (oyez-site, src/content.config.ts).
const DESCRIPTION: std::ops::RangeInclusive<usize> = 50..=170;

/// `text` in at most `most` characters: whole when it fits, else cut after its last whole word
/// that leaves room for `…`.
fn cut_at_word(text: &str, most: usize) -> String {
    if text.chars().count() <= most {
        return text.to_string();
    }
    let room: String = text.chars().take(most.saturating_sub(1)).collect();
    let next = text.chars().nth(room.chars().count());
    let kept = match next {
        Some(' ') => room.as_str(),
        _ => room.rsplit_once(' ').map_or(room.as_str(), |(words, _)| words),
    };
    format!("{}\u{2026}", kept.trim_end_matches([' ', ',', ';', ':']))
}

/// The release's notes page for the site's docs: its frontmatter, then the headline and the rest.
pub fn release_page(version: &str, entry: &Entry) -> Result<String, String> {
    let Some(release) = Version::parse(version) else {
        return Err(format!("version {version} is not major.minor.patch"));
    };
    let date =
        entry.date.as_deref().and_then(date_in_words).ok_or_else(|| {
            format!("CHANGELOG.md's {version} has no date its page can say: `## {version} · YYYY-MM-DD`")
        })?;
    // Kept within the docs' bounds here, so the site's build never refuses what a release wrote:
    // a long headline is cut there at a word, and is whole on the page.
    let said = format!("What changed in oyez {version}, released {date}: ");
    let description = format!("{said}{}", cut_at_word(&entry.headline, DESCRIPTION.end() - said.chars().count()));
    if !DESCRIPTION.contains(&description.chars().count()) {
        return Err(format!(
            "CHANGELOG.md's {version} headline is too short for its page's description: {description}"
        ));
    }
    let quoted = |text: &str| format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""));
    // Newest first in the docs' sidebar.
    let order = -(i64::from(release.major) * 1_000_000 + i64::from(release.minor) * 1_000 + i64::from(release.patch));
    let mut page = format!(
        "---\ntitle: {}\ndescription: {}\nsection: releases\norder: {order}\n---\n\n**{}**\n",
        quoted(version),
        quoted(&description),
        entry.headline
    );
    if !entry.body.is_empty() {
        page.push_str(&format!("\n{}\n", entry.body));
    }
    page.push_str(&format!(
        "\n[Download oyez {version}](https://github.com/{REPO}/releases/tag/v{version}), or `brew upgrade --cask oyez`.\n"
    ));
    Ok(page)
}

/// `2026-12-20` as `20 December 2026`; `None` for anything else.
fn date_in_words(date: &str) -> Option<String> {
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let mut parts = date.split('-');
    let (year, month, day) = (parts.next()?, parts.next()?, parts.next()?);
    let number = |part: &str, width: usize| (part.len() == width).then(|| part.parse::<usize>().ok()).flatten();
    let (year, month, day) = (number(year, 4)?, number(month, 2)?, number(day, 2)?);
    let month = MONTHS.get(month.checked_sub(1)?)?;
    (parts.next().is_none() && (1..=31).contains(&day)).then(|| format!("{day} {month} {year}"))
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

/// What a copy of oyez without Homebrew does with the DMG at `dmg` (`core::install`), run here
/// on a copy of `app` in a folder of its own, with a release's trust: checked (its SHA-256, the
/// Developer ID of oyez's team, Gatekeeper, `version`) and swapped in. So a release its own
/// updater would refuse is never published.
pub fn updater_installs(app: &Path, dmg: &Path, version: &str) -> Result<(), String> {
    use oyez_core::install::{self, APP, Trust};
    let version = Version::parse(version).ok_or_else(|| format!("{version} is not a version"))?;
    let dir = dmg.with_file_name("updater");
    let _ = std::fs::remove_dir_all(&dir);
    let copy = dir.join(APP);
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    run(Command::new("ditto").arg(app).arg(&copy))?;
    let sum = install::sha256(dmg).map_err(|e| format!("{}: {e}", dmg.display()))?;
    let installed = install::install_from(dmg, &sum, version, &copy, &Trust::release(), &dir.join("scratch"));
    let _ = std::fs::remove_dir_all(&dir);
    installed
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

/// The feed's signature of `line`, base64, made with the key in the login keychain: read into
/// memory and given to `openssl` on its standard input, never written to disk.
pub fn sign_feed(line: &str, scratch: &Path) -> Result<String, String> {
    let key = said(Command::new("security").args(["find-generic-password", "-s", FEED_KEY, "-w"])).map_err(|why| {
        format!("the feed key `{FEED_KEY}` is not in the login keychain ({why}): docs/plans/app-updates.md")
    })?;
    let key = oyez_core::base64::decode(key.trim().as_bytes())
        .ok_or_else(|| format!("the feed key `{FEED_KEY}` in the keychain is not base64"))?;
    sign_with(&key, line, scratch)
}

/// `line` signed with `key` (an EC private key, DER): ECDSA over its SHA-256, as the app checks.
pub fn sign_with(key: &[u8], line: &str, scratch: &Path) -> Result<String, String> {
    use std::io::Write;
    use std::process::Stdio;
    std::fs::create_dir_all(scratch).map_err(|e| format!("{}: {e}", scratch.display()))?;
    let (text, signature) = (scratch.join("line"), scratch.join("signature"));
    std::fs::write(&text, line).map_err(|e| format!("{}: {e}", text.display()))?;
    let mut openssl = Command::new("openssl")
        .args(["dgst", "-sha256", "-keyform", "DER", "-sign", "/dev/stdin", "-out"])
        .arg(&signature)
        .arg(&text)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("openssl: {e}"))?;
    let given = openssl.stdin.take().map(|mut stdin| stdin.write_all(key));
    let out = openssl.wait_with_output().map_err(|e| format!("openssl: {e}"))?;
    let signed = std::fs::read(&signature);
    let _ = std::fs::remove_file(&text);
    let _ = std::fs::remove_file(&signature);
    match (given, out.status.success(), signed) {
        (Some(Ok(())), true, Ok(signed)) if !signed.is_empty() => Ok(oyez_core::base64::encode(&signed)),
        _ => Err(format!("openssl could not sign the feed: {}", String::from_utf8_lossy(&out.stderr).trim())),
    }
}

/// Where a user's download of `version` comes from: the cask's URL, then the site's latest.
pub fn downloads(version: &str) -> [String; 2] {
    [
        format!("https://github.com/{REPO}/releases/download/v{version}/{DMG}"),
        format!("https://github.com/{REPO}/releases/latest/download/{DMG}"),
    ]
}

/// Whether the live feed names `version`: until the site has deployed, it names the one before.
/// Its signature is `feed_verifies`'s to check.
pub fn feed_names(feed: &str, version: &str) -> Result<(), String> {
    let read = oyez_core::updates::read(feed, |_, _| true)
        .map_err(|refused| format!("the live feed does not read as the app reads it: {refused:?}"))?;
    let named = read.version.to_string();
    (named == version).then_some(()).ok_or_else(|| format!("the live feed names {named}, not {version}"))
}

/// Whether `feed` reads as the app reads it, its signature checked against the app's own keys.
pub fn feed_verifies(feed: &str, scratch: &Path) -> Result<(), String> {
    feed_verifies_with(oyez_core::updates::FEED_KEYS, feed, scratch)
}

/// `feed_verifies`, against `keys`: the app's reader, `openssl` for the signature.
pub fn feed_verifies_with(keys: &[&str], feed: &str, scratch: &Path) -> Result<(), String> {
    let verifies = |line: &[u8], signature: &[u8]| {
        keys.iter().filter_map(|key| public_key_pem(key)).any(|pem| openssl_verifies(&pem, line, signature, scratch))
    };
    match oyez_core::updates::read(feed, verifies) {
        Ok(_) => Ok(()),
        Err(refused) => Err(format!("the feed would be refused by the app: {refused:?}")),
    }
}

/// Whether `signature` is `pem`'s over `line`, as `openssl` checks it.
fn openssl_verifies(pem: &str, line: &[u8], signature: &[u8], scratch: &Path) -> bool {
    let (key, text, signed) = (scratch.join("key.pem"), scratch.join("line"), scratch.join("signature"));
    let written = std::fs::create_dir_all(scratch)
        .and_then(|()| std::fs::write(&key, pem))
        .and_then(|()| std::fs::write(&text, line))
        .and_then(|()| std::fs::write(&signed, signature));
    let verified = written.is_ok()
        && Command::new("openssl")
            .args(["dgst", "-sha256", "-verify"])
            .arg(&key)
            .arg("-signature")
            .arg(&signed)
            .arg(&text)
            .output()
            .is_ok_and(|out| out.status.success());
    for file in [key, text, signed] {
        let _ = std::fs::remove_file(file);
    }
    verified
}

/// Who a release commits as: `repo`'s own identity, set in its config (`--local`), never the
/// Mac's global one, which may be another account's (a work address was published this way, 13
/// December 2026). None set is said, never filled in.
pub fn identity(repo: &Path) -> Result<(String, String), String> {
    let local = |key: &str| {
        said(Command::new("git").current_dir(repo).args(["config", "--local", key]))
            .ok()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
            .ok_or_else(|| {
                format!(
                    "{} has no {key} of its own: set its user.name and user.email there (git config user.email ...) to publish as them",
                    repo.display()
                )
            })
    };
    Ok((local("user.name")?, local("user.email")?))
}

/// `git commit` in `folder`, as `who` (name, email), author and committer both.
pub fn commit_as(folder: &Path, who: &(String, String), message: &str) -> Result<(), String> {
    let (name, email) = who;
    run(Command::new("git")
        .current_dir(folder)
        .args(["commit", "--quiet", "-m", message])
        .envs([("GIT_AUTHOR_NAME", name), ("GIT_COMMITTER_NAME", name)])
        .envs([("GIT_AUTHOR_EMAIL", email), ("GIT_COMMITTER_EMAIL", email)]))
}

/// `git push` in `folder`, never waiting on a dead connection or a prompt: ssh gives up after 15 s
/// unanswered (a push the Mac slept through hung for hours, 13 December 2026).
pub fn push(folder: &Path) -> Result<(), String> {
    let ssh = std::env::var("GIT_SSH_COMMAND").unwrap_or_else(|_| {
        "ssh -o BatchMode=yes -o ConnectTimeout=15 -o ServerAliveInterval=15 -o ServerAliveCountMax=1".into()
    });
    run(Command::new("git")
        .current_dir(folder)
        .args(["push", "--quiet"])
        .env("GIT_SSH_COMMAND", ssh)
        .env("GIT_TERMINAL_PROMPT", "0"))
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
    fn the_top_entry_gives_the_headline_the_rest_and_its_date() {
        let entry = changelog_entry(CHANGELOG, "0.2.0").unwrap();
        assert_eq!(entry.headline, "Reorder kanban boards");
        assert_eq!(entry.body, "- Drag a board in the sidebar.");
        assert_eq!(entry.date.as_deref(), Some("2026-12-20"));
        assert_eq!(changelog_entry("## 0.1.0\nThe first\n", "0.1.0").unwrap().date, None);
    }

    #[test]
    fn the_releases_before_the_top_are_its_earlier_ones_newest_first_at_most_twenty() {
        let earlier = changelog_earlier(CHANGELOG);
        assert_eq!(earlier, [Earlier { version: Version::parse("0.1.0").unwrap(), headline: "The first oyez".into() }]);
        let many: String =
            (0..30).rev().map(|patch| format!("## 0.1.{patch} · 2026-12-13\nFix {patch}\n\n- a fix\n\n")).collect();
        let earlier = changelog_earlier(&format!("# Changelog\n\n{many}"));
        assert_eq!(earlier.len(), oyez_core::updates::EARLIER);
        assert_eq!((earlier[0].version.to_string(), earlier[0].headline.as_str()), ("0.1.28".into(), "Fix 28"));
        assert_eq!(earlier[19].version.to_string(), "0.1.9");
    }

    #[test]
    fn an_earlier_entry_without_a_version_or_headline_is_left_out() {
        let changelog = "## 0.4.0 · 2026-12-27\nTop\n\n## 0.3.0 · 2026-12-20\n- no headline\n\n## unreleased\nSoon\n\n## 0.2.0\nReorder your boards\n";
        let earlier = changelog_earlier(changelog);
        assert_eq!(earlier.iter().map(|listed| listed.version.to_string()).collect::<Vec<_>>(), ["0.2.0"]);
    }

    const SUM: &str = "b4859a3fe09f1faac56a6c9f8aa77a56362166f141a4a04ad34d6c8b8649feb5";

    #[test]
    fn the_app_in_the_dmg_is_the_one_a_copy_updating_itself_looks_for() {
        assert_eq!(format!("{}.app", crate::bundle::NAME), oyez_core::install::APP);
        assert_eq!(IDENTIFIER, oyez_core::updates::RELEASE_IDENTIFIER, "the identifier its trust asks");
    }

    #[test]
    fn the_feed_line_names_the_dmg_on_github_with_its_sha256_as_the_app_reads_it() {
        let line = feed_line("0.2.0", "Reorder kanban boards", &[], SUM);
        let release = oyez_core::updates::read(&format!("{line}\nAAAA\n"), |_, _| true).unwrap();
        let dmg = release.dmg.expect("named");
        assert_eq!(dmg.url, "https://github.com/xd4v/oyez/releases/download/v0.2.0/oyez.dmg");
        assert_eq!(dmg.sha256, SUM);
    }

    #[test]
    fn github_says_the_sha256_of_the_dmg_it_serves() {
        let said = "false\noyez.dmg\tsha256:B4859A3FE09F1FAAC56A6C9F8AA77A56362166F141A4A04AD34D6C8B8649FEB5\nnotes.md\tsha256:00";
        assert_eq!(served_sha256(said), Some(SUM.to_string()));
        assert_eq!(served_sha256("false\nnotes.md\tsha256:00"), None, "no DMG");
        assert_eq!(served_sha256("false\noyez.dmg\t"), None, "no digest yet");
    }

    #[test]
    fn the_feed_line_lists_the_earlier_releases_as_the_app_reads_them() {
        let earlier = changelog_earlier(CHANGELOG);
        let line = feed_line("0.2.0", "Reorder kanban boards", &earlier, SUM);
        let release = oyez_core::updates::read(&format!("{line}\nAAAA\n"), |_, _| true).unwrap();
        assert_eq!(release.earlier, earlier);
    }

    #[test]
    fn the_fullest_feed_is_within_what_every_copy_reads() {
        // Every headline at its longest, each character four bytes in UTF-8.
        let longest = "\u{10348}".repeat(MAX_HEADLINE);
        let earlier: Vec<Earlier> = (0..oyez_core::updates::EARLIER)
            .map(|patch| Earlier {
                version: Version::parse(&format!("10.10.{patch}")).unwrap(),
                headline: longest.clone(),
            })
            .collect();
        let line = feed_line("10.11.0", &longest, &earlier, SUM);
        let signature = "A".repeat(100);
        assert!(line.len() + signature.len() + 2 <= oyez_core::updates::MAX_FEED, "{} bytes", line.len());
    }

    #[test]
    fn the_feed_line_is_what_the_app_reads_and_links_only_to_the_site() {
        let line = feed_line("0.1.0", "Never leave an agent waiting.", &[], SUM);
        assert!(!line.contains('\n'), "one line: {line}");
        let release = oyez_core::updates::read(&format!("{line}\nAAAA\n"), |_, _| true).unwrap();
        assert_eq!(release.version.to_string(), "0.1.0");
        assert_eq!(release.headline, "Never leave an agent waiting.");
        assert_eq!(release.notes, "https://oyez.sh/docs/releases/0.1.0");
        assert!(NOTES.starts_with(oyez_core::updates::SITE));
        let quoted = feed_line("0.1.0", "Say \"done\"", &[], SUM);
        assert_eq!(
            oyez_core::updates::read(&format!("{quoted}\nAAAA\n"), |_, _| true).unwrap().headline,
            "Say \"done\""
        );
    }

    #[test]
    fn a_public_key_is_given_to_openssl_as_its_pem() {
        let point = oyez_core::updates::FEED_KEYS[0];
        let pem = public_key_pem(point).unwrap();
        assert!(
            pem.starts_with("-----BEGIN PUBLIC KEY-----\n") && pem.ends_with("-----END PUBLIC KEY-----\n"),
            "{pem}"
        );
        // SubjectPublicKeyInfo for P-256 is a fixed 26-byte prefix, then the point: 91 bytes.
        let body: String = pem.lines().filter(|line| !line.starts_with("-----")).collect();
        assert_eq!(oyez_core::base64::decode(body.as_bytes()).unwrap().len(), 91);
        assert!(public_key_pem("not a key").is_none());
        assert!(public_key_pem("AAAA").is_none(), "not a 65-byte point");
    }

    #[test]
    fn the_notes_page_holds_the_headline_and_the_rest_with_what_the_docs_ask() {
        let entry = changelog_entry(CHANGELOG, "0.2.0").unwrap();
        let page = release_page("0.2.0", &entry).unwrap();
        assert!(page.starts_with("---\ntitle: \"0.2.0\"\n"), "{page}");
        assert!(page.contains("\nsection: releases\n"), "{page}");
        assert!(page.contains("\norder: -2000\n"), "newest first: {page}");
        let description = page.lines().find_map(|line| line.strip_prefix("description: ")).unwrap();
        let description = description.trim_matches('"');
        assert!((50..=170).contains(&description.chars().count()), "the docs' bounds: {description}");
        assert!(
            description.contains("Reorder kanban boards") && description.contains("20 December 2026"),
            "{description}"
        );
        assert!(page.contains("\n---\n\n**Reorder kanban boards**\n\n- Drag a board in the sidebar.\n"), "{page}");
        assert!(page.contains("https://github.com/xd4v/oyez/releases/tag/v0.2.0"), "{page}");
        let undated = Entry { date: None, ..entry.clone() };
        assert!(release_page("0.2.0", &undated).unwrap_err().contains("date"));
        // The longest headline a changelog takes: the description cuts it at a word, the page
        // keeps it whole.
        let longest = format!("{}words", "word ".repeat(27));
        assert_eq!(longest.chars().count(), 140);
        let long = Entry { headline: longest.clone(), ..entry };
        let page = release_page("0.2.0", &long).unwrap();
        let description = page.lines().find_map(|line| line.strip_prefix("description: ")).unwrap().trim_matches('"');
        assert!((50..=170).contains(&description.chars().count()), "the docs' bounds: {description}");
        assert!(description.ends_with("word\u{2026}"), "cut at a word: {description}");
        assert!(page.contains(&format!("**{longest}**")), "{page}");
    }

    #[test]
    fn a_headline_is_at_most_140_characters() {
        let entry = |headline: &str| changelog_entry(&format!("## 0.2.0 · 2026-12-20\n{headline}\n"), "0.2.0");
        assert!(entry(&"a".repeat(140)).is_ok());
        let why = entry(&"a".repeat(141)).unwrap_err();
        assert!(why.contains("141") && why.contains("140"), "{why}");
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
        let entry = Entry { headline: "Reorder kanban boards".into(), body: "- Drag a board.".into(), date: None };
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

    #[test]
    fn a_dmg_made_from_this_commit_and_version_is_reused() {
        let note = made_note("abc123", "0.2.0", "f00d");
        assert_eq!(made_from(&note, "abc123", "0.2.0").as_deref(), Some("f00d"));
        assert_eq!(made_from(&note, "def456", "0.2.0"), None, "main moved on: made again");
        assert_eq!(made_from(&note, "abc123", "0.2.1"), None);
        assert_eq!(made_from("", "abc123", "0.2.0"), None);
        assert_eq!(made_from("commit abc123\nversion 0.2.0\n", "abc123", "0.2.0"), None, "no sum, no reuse");
    }

    #[test]
    fn a_user_s_download_is_the_cask_s_and_the_latest() {
        let [cask_url, latest] = downloads("0.2.0");
        assert!(cask("0.2.0", "f00d").contains(&cask_url.replace("v0.2.0", "v#{version}")), "{cask_url}");
        assert_eq!(latest, "https://github.com/xd4v/oyez/releases/latest/download/oyez.dmg");
    }

    #[test]
    fn the_live_feed_names_this_release_once_the_site_has_deployed() {
        let feed = |version: &str| format!("{}\nAAAA\n", feed_line(version, "Reorder", &[], SUM));
        assert_eq!(feed_names(&feed("0.2.0"), "0.2.0"), Ok(()));
        let before = feed_names(&feed("0.1.0"), "0.2.0").unwrap_err();
        assert!(before.contains("0.1.0") && before.contains("0.2.0"), "{before}");
        assert!(feed_names("<html>not found</html>", "0.2.0").is_err());
    }
}

//! `cargo xtask bundle [--release]`: builds the app and `oyez`, then makes
//! `target/<profile>/oyez.app` (`docs/plans/dev-bundle.md`), the notices of what it ships in it
//! (`xtask::licences`).
//! `cargo xtask install`: the release bundle, copied into /Applications.
//! `cargo xtask release [--publish]`: oyez for every Mac, a universal bundle signed with the
//! Developer ID, notarized and stapled, in a DMG signed, notarized and stapled too
//! (`xtask::release`); `--publish`, from main as pushed, asks, then a GitHub Release, the cask, and
//! last the site's notes page and signed update feed; `--feed`, those two alone, for a release out;
//! `--samples`, one of each file this version writes, kept for every later one to read; `--new
//! [minor|patch]`, the next release's card on the `releases` board (`docs/RELEASING.md`);
//! `--upgrades`, every past release's `oyez` on what this one writes, and the permissions kept;
//! `--published`, once it is out, what a user's download and update check get.
//! `cargo xtask check [--all | --since <ref> | --budgets]`: before a commit, formatting, clippy and the tests
//! of what changed; `--since <ref>`, what a branch changed since it left `<ref>` too (a task signed
//! off, all committed); `--all`, before a push, every test and a build (`xtask::check`).
//! `cargo xtask mockups`: the mockups served on this Mac with the comment tool (`xtask::mockups`).
//! `cargo xtask shot <mockup>`: a mockup drawn to a PNG in `target/mockups/` (`xtask::shot`).

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use std::time::Instant;

use xtask::{bundle, check, licences, mockups, next, release, shot, upgrades};

const USAGE: &str = "usage: cargo xtask bundle [--release] | cargo xtask install | cargo xtask release [--publish [--yes] | --feed | --samples | --new [minor | patch] | --upgrades | --published] | cargo xtask check [--all | --since <ref>] | cargo xtask mockups | cargo xtask shot <mockup> | cargo xtask messages";

/// The ports the mockups are served on, the first free one taken: one per checkout running it.
const MOCKUP_PORTS: std::ops::Range<u16> = 4300..4320;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let release = match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["bundle"] => false,
        ["bundle", "--release"] => true,
        ["check"] => return said(run_check(false, None)),
        ["check", "--all"] => return said(run_check(true, None)),
        ["check", "--since", base] => return said(run_check(false, Some(base))),
        ["check", "--budgets"] => return said(run_budgets()),
        ["install"] => return said(install()),
        ["release"] => return said(make_release(Publish::No)),
        ["release", "--publish"] => return said(make_release(Publish::Asking)),
        ["release", "--publish", "--yes"] => return said(make_release(Publish::Told)),
        ["release", "--feed"] => return said(feed_only()),
        ["release", "--samples"] => return said(write_samples()),
        ["release", "--upgrades"] => return said(check_upgrades()),
        ["release", "--published"] => return said(check_published()),
        ["release", "--new"] => return said(new_release(None)),
        ["release", "--new", bump] => return said(new_release(Some(bump))),
        ["mockups"] => return said(serve_mockups()),
        ["shot", name] => return said(make_shot(name)),
        ["messages"] => return said(list_unlisted()),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::FAILURE;
        }
    };
    match make(release) {
        Ok(app) => {
            println!("made {}\nopen it with: open {}", app.display(), app.display());
            ExitCode::SUCCESS
        }
        Err(why) => {
            eprintln!("xtask: {why}");
            ExitCode::FAILURE
        }
    }
}

fn make(release: bool) -> Result<PathBuf, String> {
    let root = root()?;
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let mut build = Command::new(cargo);
    build.current_dir(&root).args(["build", "--locked"]);
    for package in bundle::PACKAGES {
        build.args(["-p", package]);
    }
    if release {
        build.arg("--release");
    }
    let built = build.status().map_err(|e| format!("cargo build: {e}"))?;
    if !built.success() {
        return Err("cargo build failed".into());
    }
    let out = target(&root).join(if release { "release" } else { "debug" });
    let (app, oyez) = (out.join(bundle::EXECUTABLE), out.join("oyez"));
    let icon = root.join("crates/app/icon/AppIcon.icns");
    let licences = out.join(licences::FILE);
    licences::write(&root, &licences)?;
    let bundled = out.join(format!("{}.app", bundle::NAME));
    let plist = bundle::info_plist(bundle::IDENTIFIER, env!("CARGO_PKG_VERSION"));
    bundle::make(&bundled, &[&app, &oyez], &[&icon, &licences], &plist, bundle::Signing::AdHoc)?;
    Ok(bundled)
}

/// `cargo xtask install`: the release bundle, made and copied into /Applications, where macOS
/// keeps apps; then what to do once.
fn install() -> Result<(), String> {
    let app = make(true)?;
    let installed = bundle::install(&app, Path::new("/Applications"))?;
    println!("installed {}", installed.display());
    println!("quit oyez if it runs, then open it from /Applications");
    println!("once: Settings › Agents, reconnect, so agents call the oyez inside it");
    Ok(())
}

/// Whether a release run publishes what it made, and whether it asks first.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Publish {
    No,
    Asking,
    /// `--yes`: a hook's, which has no one to ask; moving the card to released was the yes.
    Told,
}

/// `cargo xtask release`: what can stop it is checked first (the version and its changelog entry,
/// the Developer ID, the notarization key; to publish, main as pushed and nothing uncommitted),
/// then each step said with its time, the first to fail ending it. The DMG is left in
/// `target/universal/release/`, with a note of the commit it was made from: a run from that
/// commit again (the review made it, the sign-off publishes it) takes it as it is. Only
/// `publish` sends it anywhere, and asks first unless told.
fn make_release(publish: Publish) -> Result<(), String> {
    let (root, version, entry) = release_entry()?;
    release::samples_written(&root, version)?;
    let commit = git(&root, &["rev-parse", "HEAD"])?.trim().to_string();
    if publish != Publish::No {
        main_as_pushed(&root, &commit)?;
        release::identity(&root)?;
        let tag = format!("v{version}");
        if Command::new("gh")
            .args(["release", "view", &tag, "--repo", release::REPO])
            .output()
            .is_ok_and(|out| out.status.success())
        {
            return Err(format!("{tag} is released already: set the next version in Cargo.toml"));
        }
        gh(&["repo", "view", release::TAP, "--json", "name"])
            .map_err(|why| format!("the tap {} cannot be reached: {why}", release::TAP))?;
    }
    let out = target(&root).join("universal/release");
    let dmg = out.join(release::DMG);
    let made = out.join(release::MADE);
    let reused = made_here(&out, &commit, version);
    let sha256 = match reused {
        Some(sum) => {
            println!("release: oyez {version}, \"{}\", its DMG made from {commit} already", entry.headline);
            sum
        }
        None => {
            // A note is only beside a DMG made whole: one this run fails to make has none.
            match std::fs::remove_file(&made) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(format!("{}: {e}", made.display())),
                _ => {}
            }
            let sum = build_release(&root, version, &entry)?;
            std::fs::write(&made, release::made_note(&commit, version, &sum))
                .map_err(|e| format!("{}: {e}", made.display()))?;
            sum
        }
    };
    println!("made {}\nsha256 {sha256}", dmg.display());
    if publish == Publish::No {
        return Ok(());
    }
    let tag = format!("v{version}");
    println!(
        "\npublish oyez {version} from {commit}:\n  github.com/{}/releases/tag/{tag}, {} (a draft, checked, then the latest)\n  the cask in {}\n",
        release::REPO,
        release::DMG,
        release::TAP
    );
    if publish == Publish::Asking {
        print!("publish? [y/N] ");
        let _ = std::io::Write::flush(&mut std::io::stdout());
        let mut answer = String::new();
        std::io::stdin().read_line(&mut answer).map_err(|e| format!("stdin: {e}"))?;
        if !answer.trim().eq_ignore_ascii_case("y") {
            println!("release: not published; the DMG stays in {}", out.display());
            return Ok(());
        }
    }
    let notes = out.join("notes.md");
    std::fs::write(&notes, release::notes(&entry, &commit, &sha256))
        .map_err(|e| format!("{}: {e}", notes.display()))?;
    let drafted = step("a draft GitHub Release with the DMG", &mut || {
        let (dmg, notes) = (dmg.to_string_lossy(), notes.to_string_lossy());
        let title = format!("oyez {version}");
        gh(&[
            "release",
            "create",
            &tag,
            &dmg,
            "--repo",
            release::REPO,
            "--draft",
            "--target",
            &commit,
            "--title",
            &title,
            "--notes-file",
            &notes,
        ])
        .map(|_| ())
    });
    let checked = drafted.and_then(|()| {
        step("the DMG downloaded back and checked", &mut || {
            let back = out.join("downloaded");
            let _ = std::fs::remove_dir_all(&back);
            let folder = back.to_string_lossy();
            gh(&["release", "download", &tag, "--repo", release::REPO, "--pattern", release::DMG, "--dir", &folder])?;
            let copy = back.join(release::DMG);
            let downloaded = release::sha256(&copy)?;
            if downloaded != sha256 {
                return Err(format!("the copy on GitHub is not the DMG made: {downloaded}, not {sha256}"));
            }
            release::staple_holds(&copy)?;
            release::assess_dmg(&copy)
        })
    });
    if let Err(why) = checked {
        // Never left as a draft that makes the next run say it is released: it goes (a draft's
        // tag is only made when it is published, so there is none to remove).
        return Err(match gh(&["release", "delete", &tag, "--repo", release::REPO, "--yes"]) {
            Ok(_) => format!("{why}; the draft was deleted, nothing was published"),
            Err(left) => format!("{why}; nothing was published, and a draft, if one was made, is left ({left})"),
        });
    }
    step("the release published, the latest", &mut || {
        gh(&["release", "edit", &tag, "--repo", release::REPO, "--draft=false", "--latest"]).map(|_| ())
    })?;
    let cask = step("the cask, in the tap", &mut || {
        let tap = out.join("tap");
        let _ = std::fs::remove_dir_all(&tap);
        gh(&["repo", "clone", release::TAP, &tap.to_string_lossy(), "--", "--quiet", "--depth", "1"])?;
        let casks = tap.join("Casks");
        std::fs::create_dir_all(&casks).map_err(|e| format!("{}: {e}", casks.display()))?;
        std::fs::write(casks.join("oyez.rb"), release::cask(version, &sha256)).map_err(|e| format!("oyez.rb: {e}"))?;
        git(&tap, &["add", "Casks/oyez.rb"])?;
        release::commit_as(&tap, &release::identity(&root)?, &format!("oyez {version}"))?;
        release::push(&tap)
    });
    // The release is out by now: a cask that failed is said with what is left to do by hand.
    cask.map_err(|why| {
        format!("{why}\nv{version} is published; the cask is not: put {} in {} by hand", "Casks/oyez.rb", release::TAP)
    })?;
    println!("published: https://github.com/{}/releases/tag/{tag}", release::REPO);
    // Last: the feed never names a release before its download and its cask are there.
    step("the notes page and the update feed, on the site", &mut || publish_feed(version, &entry, &out))
        .map_err(|why| format!("{why}\nv{version} is published; its feed is not: cargo xtask release --feed"))
}

/// The SHA-256 of the DMG in `out`, when its note says it was made whole from `commit` as
/// `version` and it is still that DMG: what the review made, for the sign-off to publish.
fn made_here(out: &Path, commit: &str, version: &str) -> Option<String> {
    let note = std::fs::read_to_string(out.join(release::MADE)).ok()?;
    let sum = release::made_from(&note, commit, version)?;
    release::sha256(&out.join(release::DMG)).is_ok_and(|now| now == sum).then_some(sum)
}

/// Builds, signs, notarizes and staples the app and its DMG into `target/universal/release/`,
/// each step said with its time: the DMG's SHA-256.
fn build_release(root: &Path, version: &str, entry: &release::Entry) -> Result<String, String> {
    let found = Command::new("security").args(["find-identity", "-v", "-p", "codesigning"]).output();
    let found = found.map_err(|e| format!("security: {e}"))?;
    let identity = release::developer_id(&String::from_utf8_lossy(&found.stdout))?;
    release::notary_ready()?;
    println!("release: oyez {version}, \"{}\", signed as {}", entry.headline, identity.name);
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let target = target(root);
    for triple in release::TARGETS {
        step(&format!("build for {triple}"), &mut || {
            let mut build = Command::new(&cargo);
            build.current_dir(root).args(["build", "--locked", "--release", "--target", triple]);
            for package in bundle::PACKAGES {
                build.args(["-p", package]);
            }
            let built = build.status().map_err(|e| format!("cargo build: {e}"))?;
            built.success().then_some(()).ok_or_else(|| "cargo build failed".to_string())
        })?;
    }
    let out = target.join("universal/release");
    std::fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
    let (app_bin, oyez) = (out.join(bundle::EXECUTABLE), out.join("oyez"));
    step("join each binary for Apple silicon and Intel", &mut || {
        for binary in [bundle::EXECUTABLE, "oyez"] {
            let parts: Vec<PathBuf> =
                release::TARGETS.iter().map(|triple| target.join(triple).join("release").join(binary)).collect();
            release::universal(&parts, &out.join(binary))?;
        }
        Ok(())
    })?;
    let app = out.join(format!("{}.app", bundle::NAME));
    let signing = bundle::Signing::DeveloperId(&identity.sha1);
    step("bundle, signed with the Developer ID", &mut || {
        let icon = root.join("crates/app/icon/AppIcon.icns");
        let licences = out.join(licences::FILE);
        licences::write(root, &licences)?;
        let plist = bundle::info_plist(release::IDENTIFIER, version);
        bundle::make(&app, &[&app_bin, &oyez], &[&icon, &licences], &plist, signing)
    })?;
    step("notarize the app (Apple, a few minutes)", &mut || release::notarize(&app))?;
    step("staple the app", &mut || release::staple(&app))?;
    let dmg = out.join(release::DMG);
    step("the DMG, signed", &mut || release::disk_image(&app, &dmg, signing))?;
    step("notarize the DMG (Apple, a few minutes)", &mut || release::notarize(&dmg))?;
    step("staple the DMG", &mut || release::staple(&dmg))?;
    step("Gatekeeper's verdict", &mut || release::assess(&app, &dmg))?;
    step("oyez's own update puts the DMG in place", &mut || release::updater_installs(&app, &dmg, version))?;
    release::sha256(&dmg)
}

/// One step of a release, said as it starts and with its time as it ends; its failure names it.
fn step(label: &str, work: &mut dyn FnMut() -> Result<(), String>) -> Result<(), String> {
    println!("release: {label}");
    let started = Instant::now();
    work().map_err(|why| format!("{label}: {why}"))?;
    println!("release: {label}: ok, {:.1}s", started.elapsed().as_secs_f32());
    Ok(())
}

/// `cargo xtask release --upgrades`: each release out, its `oyez` (downloaded once, kept in
/// `~/Library/Caches/oyez-release/`), reads what this version writes and moves a task in it, and
/// its own updater puts this version's DMG in place (the code its copies out there run); and
/// the app the review made keeps the last release's designated requirement, so macOS keeps the
/// permissions it gave. After `cargo xtask release`, from the same commit.
fn check_upgrades() -> Result<(), String> {
    let version = env!("CARGO_PKG_VERSION");
    release::shippable(version)?;
    let root = root()?;
    let listed = gh(&["release", "list", "--repo", release::REPO, "--json", "tagName,isDraft", "--limit", "1000"])?;
    let past: Vec<_> = upgrades::released(&listed)?.into_iter().filter(|past| past.to_string() != version).collect();
    let Some(last) = past.first().copied() else {
        println!("release: no release before {version}: nothing to upgrade from");
        return Ok(());
    };
    let home = std::env::var_os("HOME").map(PathBuf::from).ok_or("no home folder")?;
    let cache = home.join("Library/Caches/oyez-release");
    let out = target(&root).join("universal/release");
    let sha256 = made_here(&out, git(&root, &["rev-parse", "HEAD"])?.trim(), version)
        .ok_or("no DMG made from this commit: cargo xtask release first, this reads what it made")?;
    for older in &past {
        let kept = past_release(&cache, &older.to_string())?;
        step(&format!("oyez {older} reads and moves a task in what {version} writes"), &mut || {
            old_reads_new(&kept.join("oyez"))
        })?;
        step(&format!("oyez {older}'s own update puts {version}'s DMG in place"), &mut || {
            past_updater_installs(&kept.join("oyez"), &out, &sha256, version, older)
        })?;
    }
    step(&format!("macOS keeps the permissions it gave {last}"), &mut || {
        let commit = git(&root, &["rev-parse", "HEAD"])?.trim().to_string();
        let out = target(&root).join("universal/release");
        if made_here(&out, &commit, version).is_none() {
            return Err("no app made from this commit: cargo xtask release first, this reads what it made".into());
        }
        let theirs = std::fs::read_to_string(cache.join(last.to_string()).join("requirement.txt"))
            .map_err(|e| format!("{last}'s requirement: {e}"))?;
        let app = out.join(format!("{}.app", bundle::NAME));
        let ours = upgrades::requirement(&codesign_said(&app)?).ok_or("the app made is not signed")?;
        (ours == theirs.trim()).then_some(()).ok_or_else(|| {
            format!(
                "its designated requirement changed, so macOS would ask for every permission again:\n  {last}: {}\n  {version}: {ours}",
                theirs.trim()
            )
        })
    })
}

/// The updater of the release `older` (its `oyez install-release`) puts the DMG in `out` in place
/// of a copy of the app made, in a folder of its own, with a release's trust: what each of its
/// copies out there will do. A release older than the command is said, not asked.
fn past_updater_installs(
    oyez: &Path,
    out: &Path,
    sha256: &str,
    version: &str,
    older: &oyez_core::updates::Version,
) -> Result<(), String> {
    let dir = out.join("past-updater");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let copy = dir.join(oyez_core::install::APP);
    let app = out.join(oyez_core::install::APP);
    let copied = Command::new("ditto").arg(&app).arg(&copy).status().map_err(|e| format!("ditto: {e}"))?;
    if !copied.success() {
        return Err(format!("ditto {} failed", app.display()));
    }
    let ran = Command::new(oyez)
        .args([oyez_core::install::COMMAND, &out.join(release::DMG).to_string_lossy(), sha256, version])
        .arg(&copy)
        .output()
        .map_err(|e| format!("{}: {e}", oyez.display()));
    let _ = std::fs::remove_dir_all(&dir);
    let ran = ran?;
    let said = String::from_utf8_lossy(&ran.stderr);
    match upgrades::updater_answered(ran.status.code().unwrap_or(-1), &said)? {
        true => Ok(()),
        false => {
            println!("release: oyez {older} is older than its updater could be asked: not checked");
            Ok(())
        }
    }
}

/// `cargo xtask release --published`: once it is out, what users get is this release. The cask's
/// download and the latest serve the DMG made (its SHA-256, as Homebrew checks it), and the live
/// feed verifies with the app's keys and names it, waited for while the site deploys. Nothing
/// here can take a release back: what fails is said, and is fixed by a patch.
fn check_published() -> Result<(), String> {
    let version = env!("CARGO_PKG_VERSION");
    release::shippable(version)?;
    let root = root()?;
    let commit = git(&root, &["rev-parse", "HEAD"])?.trim().to_string();
    let out = target(&root).join("universal/release");
    let made = made_here(&out, &commit, version)
        .ok_or("no DMG made from this commit here: the checks compare what is served with what was made")?;
    let scratch = out.join("published");
    let fetched = |url: &str, file: &Path| -> Result<(), String> {
        let got = Command::new("curl")
            .args(["--fail", "--silent", "--show-error", "--location", "--max-time", "120", "--output"])
            .arg(file)
            .arg(url)
            .output()
            .map_err(|e| format!("curl: {e}"))?;
        got.status
            .success()
            .then_some(())
            .ok_or_else(|| format!("{url}: {}", String::from_utf8_lossy(&got.stderr).trim()))
    };
    std::fs::create_dir_all(&scratch).map_err(|e| format!("{}: {e}", scratch.display()))?;
    for url in release::downloads(version) {
        step(&format!("{url} serves the DMG made"), &mut || {
            let file = scratch.join(release::DMG);
            fetched(&url, &file)?;
            let served = release::sha256(&file)?;
            (served == made).then_some(()).ok_or_else(|| format!("it serves {served}, not {made}"))
        })?;
    }
    step(&format!("the live feed names {version}"), &mut || {
        const TRIES: u32 = 20;
        let file = scratch.join("latest.txt");
        let mut last = String::new();
        for tried in 1..=TRIES {
            let named = fetched(oyez_core::updates::FEED, &file)
                .and_then(|()| std::fs::read_to_string(&file).map_err(|e| e.to_string()))
                .and_then(|feed| {
                    release::feed_verifies(&feed, &scratch).and_then(|()| release::feed_names(&feed, version))
                });
            match named {
                Ok(()) => return Ok(()),
                Err(why) if tried < TRIES => {
                    println!("release: {why}; the site may still be deploying: again in 15s ({tried} of {TRIES})");
                    std::thread::sleep(std::time::Duration::from_secs(15));
                    last = why;
                }
                Err(why) => last = why,
            }
        }
        Err(format!("{last}, after {} minutes", TRIES * 15 / 60))
    })
}

/// A release out, kept: its `oyez` and its app's designated requirement, from its DMG, downloaded
/// and read once. Made beside it first, so a failure leaves nothing half kept.
fn past_release(cache: &Path, version: &str) -> Result<PathBuf, String> {
    let kept = cache.join(version);
    if kept.join("oyez").is_file() && kept.join("requirement.txt").is_file() {
        return Ok(kept);
    }
    let making = cache.join(format!(".{version}-making"));
    let _ = std::fs::remove_dir_all(&making);
    std::fs::create_dir_all(&making).map_err(|e| format!("{}: {e}", making.display()))?;
    let made = step(&format!("oyez {version}, downloaded once"), &mut || {
        gh(&[
            "release",
            "download",
            &format!("v{version}"),
            "--repo",
            release::REPO,
            "--pattern",
            release::DMG,
            "--dir",
            &making.to_string_lossy(),
        ])?;
        let mount = making.join("mounted");
        let attach = Command::new("hdiutil")
            .args(["attach", "-nobrowse", "-readonly", "-noautoopen", "-mountpoint"])
            .arg(&mount)
            .arg(making.join(release::DMG))
            .output()
            .map_err(|e| format!("hdiutil: {e}"))?;
        if !attach.status.success() {
            return Err(format!("hdiutil attach: {}", String::from_utf8_lossy(&attach.stderr).trim()));
        }
        let app = mount.join(format!("{}.app", bundle::NAME));
        let read = std::fs::copy(app.join("Contents/MacOS/oyez"), making.join("oyez"))
            .map_err(|e| format!("its oyez: {e}"))
            .and_then(|_| codesign_said(&app))
            .and_then(|said| upgrades::requirement(&said).ok_or_else(|| "its app is not signed".to_string()))
            .and_then(|rule| std::fs::write(making.join("requirement.txt"), rule).map_err(|e| e.to_string()));
        // Detached whatever was read: a mounted image left behind is the user's to find.
        let detached = Command::new("hdiutil").args(["detach", "-quiet"]).arg(&mount).status();
        read?;
        detached
            .ok()
            .filter(|done| done.success())
            .map(|_| ())
            .ok_or_else(|| format!("hdiutil detach {}", mount.display()))?;
        std::fs::remove_file(making.join(release::DMG)).map_err(|e| e.to_string())?;
        std::fs::rename(&making, &kept).map_err(|e| format!("{}: {e}", kept.display()))
    });
    if made.is_err() {
        let _ = std::fs::remove_dir_all(&making);
    }
    made.map(|()| kept)
}

/// What `codesign -d -r-` says of an app: its designated requirement among it.
fn codesign_said(app: &Path) -> Result<String, String> {
    let out = Command::new("codesign").args(["-d", "-r-"]).arg(app).output().map_err(|e| format!("codesign: {e}"))?;
    let said = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    out.status.success().then_some(said.clone()).ok_or_else(|| format!("codesign -d: {}", said.trim()))
}

/// An older `oyez` on what this version writes: it reads the vault (`check`, `task list`) and
/// moves the task, its `status:` line alone changed, keys it does not know kept. In a home of its
/// own, so nothing of this Mac's is read or written.
fn old_reads_new(oyez: &Path) -> Result<(), String> {
    let scratch = std::env::temp_dir().join(format!("oyez-upgrade-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&scratch);
    let checked = (|| {
        oyez_core::samples::write(&scratch)?;
        let vault = scratch.join("vault");
        let run = |args: &[&str]| -> Result<String, String> {
            let out = Command::new(oyez)
                .arg("--vault")
                .arg(&vault)
                .args(args)
                .env("HOME", scratch.join("home"))
                .env_remove("OYEZ_VAULT")
                .env_remove("TASK_ID")
                .env_remove("OYEZ_PANE")
                .output()
                .map_err(|e| format!("{}: {e}", oyez.display()))?;
            let said = String::from_utf8_lossy(&out.stdout).into_owned();
            match out.status.success() {
                true => Ok(said),
                false => Err(format!("oyez {}: {}{}", args.join(" "), said, String::from_utf8_lossy(&out.stderr))),
            }
        };
        run(&["check"])?;
        let listed = run(&["--json", "task", "list"])?;
        if !listed.contains("drag-cards") {
            return Err(format!("oyez task list does not list the task: {listed}"));
        }
        let task = vault.join("boards/oyez/drag-cards.md");
        let before = std::fs::read_to_string(&task).map_err(|e| e.to_string())?;
        run(&["task", "move", "drag-cards", "ongoing"])?;
        let after = std::fs::read_to_string(&task).map_err(|e| e.to_string())?;
        upgrades::only_its_status(&before, &after, "ongoing")
    })();
    let _ = std::fs::remove_dir_all(&scratch);
    checked
}

/// `cargo xtask release --samples`: this version's samples, in `crates/core/tests/from/<version>/`.
fn write_samples() -> Result<(), String> {
    let version = env!("CARGO_PKG_VERSION");
    release::shippable(version)?;
    let folder = release::write_samples(&root()?, version)?;
    println!("wrote {}: commit it with the release", folder.display());
    Ok(())
}

/// `cargo xtask release --new [minor|patch]`: the next release's card, its version from the last
/// tag and the commits since (`bump` overrules), what it holds from git's task branches.
fn new_release(bump: Option<&str>) -> Result<(), String> {
    let chosen = bump
        .map(|word| next::Bump::parse(word).ok_or_else(|| format!("`{word}` is no bump: minor or patch")))
        .transpose()?;
    let root = root()?;
    let since = next::last_release(&git(&root, &["tag", "--list", "v*"])?)
        .ok_or("no release is tagged yet (v0.1.0): the first is made by hand")?;
    let tag = format!("v{since}");
    let subjects = git(&root, &["log", "--format=%s", &format!("{tag}..main")])?;
    let bump = chosen.unwrap_or_else(|| next::suggested(&subjects));
    let version = next::bumped(since, bump);
    let branches = git(
        &root,
        &["branch", "--list", "task/*", "--merged", "main", "--no-merged", &tag, "--format=%(refname:short)"],
    )?;
    let vault = oyez_core::settings::vault_root(None)?;
    let loaded = oyez_core::vault::Vault::load(&vault).map_err(|e| format!("{}: {e}", vault.display()))?;
    if loaded.board(next::BOARD).is_none() {
        return Err(format!(
            "{} has no {} board: make it as docs/RELEASING.md says, its columns and its hooks",
            vault.display(),
            next::BOARD
        ));
    }
    let held = next::held(&branches, &loaded);
    let new = oyez_core::actions::Action::TaskNew {
        title: format!("oyez {version}"),
        board: next::BOARD.to_string(),
        status: Some("ongoing".into()),
        id: Some(next::card_id(version)),
        spec: Some(next::spec(version, bump, since, &held)),
        repos: Some(vec![format!("github.com/{}", release::REPO)]),
        from: None,
    };
    let done = oyez_core::actions::perform(&vault, new, false, &oyez_core::date::today())?;
    let why = match (chosen, bump) {
        (Some(_), _) => "as asked".to_string(),
        (None, next::Bump::Minor) => format!("a feat landed since {tag}"),
        (None, next::Bump::Patch) => format!("no feat since {tag}: `--new minor` to overrule"),
    };
    println!("{}", done.out.trim_end());
    if let Some(problems) = done.problems {
        eprintln!("{}", problems.trim_end());
    }
    println!(
        "release: oyez {version}, a {} ({why}), holding {} tasks: open it in oyez, its agent drafts the notes",
        bump.name(),
        held.len()
    );
    Ok(())
}

/// `cargo xtask release --feed`: the site's notes page and signed update feed for the version
/// already out, from main as pushed (its `CHANGELOG.md` entry is the one published).
fn feed_only() -> Result<(), String> {
    let (root, version, entry) = release_entry()?;
    main_as_pushed(&root, git(&root, &["rev-parse", "HEAD"])?.trim())?;
    release::identity(&root)?;
    let out = target(&root).join("universal/release");
    publish_feed(version, &entry, &out)?;
    println!("published: {}{version} and https://oyez.sh/releases/latest.txt", release::NOTES);
    Ok(())
}

/// The release's notes page and the signed feed, in one commit to the site, so one deploy serves
/// both. Only for a release out with its DMG; the feed is checked as the app reads it first.
fn publish_feed(version: &str, entry: &release::Entry, out: &Path) -> Result<(), String> {
    let tag = format!("v{version}");
    let seen = gh(&[
        "release",
        "view",
        &tag,
        "--repo",
        release::REPO,
        "--json",
        "isDraft,assets",
        "--jq",
        ".isDraft, (.assets[] | \"\\(.name)\\t\\(.digest // \"\")\")",
    ])
    .map_err(|why| format!("{tag} is not released: {why}"))?;
    let served = release::served_sha256(&seen);
    let Some(sha256) = served.filter(|_| seen.lines().next() == Some("false")) else {
        return Err(format!("{tag} is not out with its {}: the feed never names a release before it is", release::DMG));
    };
    let page = release::release_page(version, entry)?;
    let changelog = std::fs::read_to_string(root()?.join("CHANGELOG.md")).map_err(|e| format!("CHANGELOG.md: {e}"))?;
    let line = release::feed_line(version, &entry.headline, &release::changelog_earlier(&changelog), &sha256);
    let scratch = out.join("feed");
    let feed = format!("{line}\n{}\n", release::sign_feed(&line, &scratch)?);
    release::feed_verifies(&feed, &scratch)?;
    let site = out.join("site");
    let _ = std::fs::remove_dir_all(&site);
    gh(&["repo", "clone", release::SITE_REPO, &site.to_string_lossy(), "--", "--quiet", "--depth", "1"])?;
    let written = [("public/releases/latest.txt", feed), (&*format!("src/content/docs/releases/{version}.md"), page)];
    for (file, text) in &written {
        let path = site.join(file);
        let folder = path.parent().unwrap_or(&site);
        std::fs::create_dir_all(folder)
            .and_then(|()| std::fs::write(&path, text))
            .map_err(|e| format!("{file}: {e}"))?;
        git(&site, &["add", file])?;
    }
    if git(&site, &["diff", "--cached", "--name-only"])?.trim().is_empty() {
        println!("release: the site has {tag}'s notes and feed already");
        return Ok(());
    }
    release::commit_as(
        &site,
        &release::identity(&root()?)?,
        &format!("release: oyez {version}, its notes and the update feed"),
    )?;
    release::push(&site)
}

/// The workspace, the version it ships and that version's `CHANGELOG.md` entry, or why it cannot.
fn release_entry() -> Result<(PathBuf, &'static str, release::Entry), String> {
    let version = env!("CARGO_PKG_VERSION");
    release::shippable(version)?;
    let root = root()?;
    let changelog = std::fs::read_to_string(root.join("CHANGELOG.md")).map_err(|e| format!("CHANGELOG.md: {e}"))?;
    let entry = release::changelog_entry(&changelog, version)?;
    Ok((root, version, entry))
}

/// Whether `commit` is main as GitHub has it, nothing uncommitted beside it: what is published
/// traces to its source.
fn main_as_pushed(root: &Path, commit: &str) -> Result<(), String> {
    git(root, &["fetch", "--quiet", "origin", "main"])?;
    let pushed = git(root, &["rev-parse", "origin/main"])?;
    release::publishable(&git(root, &["status", "--porcelain"])?, commit, pushed.trim())
}

/// What `gh <args>` printed, or why it failed.
fn gh(args: &[&str]) -> Result<String, String> {
    let out = Command::new("gh").args(args).output().map_err(|e| format!("gh: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "gh {} failed: {}",
            args[..2.min(args.len())].join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Serves the mockups until stopped (⌃C).
fn serve_mockups() -> Result<(), String> {
    let root = root()?;
    let listener = MOCKUP_PORTS
        .clone()
        .find_map(|port| std::net::TcpListener::bind(("127.0.0.1", port)).ok())
        .ok_or_else(|| format!("no free port in {}..{}", MOCKUP_PORTS.start, MOCKUP_PORTS.end))?;
    let server = mockups::serve::start(&root, listener).map_err(|e| format!("mockups: {e}"))?;
    println!("mockups: http://{}/", server.addr);
    println!("notes: mockups/{}; press C on a page to leave one, ⌃C here to stop", mockups::NOTES);
    loop {
        std::thread::park();
    }
}

/// Draws the mockup `name` to `target/mockups/<name>.png` with headless Chrome, its whole height.
fn make_shot(name: &str) -> Result<(), String> {
    let root = root()?;
    let file = shot::mockup_file(name);
    let mockups = root.join("mockups");
    let page = std::fs::read_to_string(mockups.join(&file)).map_err(|e| format!("mockups/{file}: {e}"))?;
    let chrome = shot::chrome(Path::exists).ok_or_else(|| {
        format!("headless Chrome is needed and was not found; looked for:\n  {}", shot::CHROMES.join("\n  "))
    })?;
    let out = target(&root).join("mockups");
    std::fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
    let stem = file.trim_end_matches(".html");
    let copy = out.join(format!("{stem}.measure.html"));
    std::fs::write(&copy, shot::measuring(&page, &mockups)).map_err(|e| format!("{}: {e}", copy.display()))?;
    let url = format!("file://{}", copy.display());
    let run = |args: &[String]| -> Result<String, String> {
        let ran = Command::new(&chrome)
            .args([
                "--headless",
                "--disable-gpu",
                "--hide-scrollbars",
                "--allow-file-access-from-files",
                "--force-prefers-reduced-motion",
            ])
            .arg("--virtual-time-budget=3000")
            .args(args)
            .arg(&url)
            .output()
            .map_err(|e| format!("{}: {e}", chrome.display()))?;
        if !ran.status.success() {
            return Err(format!("Chrome failed: {}", String::from_utf8_lossy(&ran.stderr).trim()));
        }
        Ok(String::from_utf8_lossy(&ran.stdout).into_owned())
    };
    let (width, least) = shot::WINDOW;
    let png = out.join(format!("{stem}.png"));
    let drawn = run(&[format!("--window-size={width},{least}"), "--dump-dom".into()]).and_then(|measured| {
        let height = shot::height_of(&measured);
        if height.is_none() {
            println!("shot: the page did not say its height in time; drawn {least} px tall, the least");
        }
        let height = height.unwrap_or(least).max(least);
        let args = [
            format!("--window-size={width},{height}"),
            "--force-device-scale-factor=2".into(),
            format!("--screenshot={}", png.display()),
        ];
        run(&args).map(|_| height)
    });
    // The copy goes whatever happened; one left behind is only a file in `target/`.
    let _ = std::fs::remove_file(&copy);
    let height = drawn?;
    println!("{} ({width}×{height}, at 2x)", png.display());
    Ok(())
}

/// The messages said and not in `docs/messages.md`, each as an item to fill in and paste there,
/// under its file.
fn list_unlisted() -> Result<(), String> {
    let root = root()?;
    let unlisted = xtask::messages::unlisted(&root).map_err(|e| format!("{}: {e}", root.display()))?;
    if unlisted.is_empty() {
        println!("every message is in {}", xtask::messages::CATALOG);
        return Ok(());
    }
    let mut file = "";
    for (in_file, message) in &unlisted {
        if in_file != file {
            file = in_file;
            println!("\n{file}");
        }
        let words = message.words.replace('\n', "\\n");
        let item = if words.contains('`') { format!("`` {words} ``") } else { format!("`{words}`") };
        println!("- {item}\n  where, when (line {})\n  > as it reads", message.line);
    }
    Err(format!("{} not in {}", unlisted.len(), xtask::messages::CATALOG))
}

fn said(done: Result<(), String>) -> ExitCode {
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("xtask: {why}");
            ExitCode::FAILURE
        }
    }
}

/// Where cargo builds: `CARGO_TARGET_DIR`, else the workspace's `target/`.
fn target(root: &Path) -> PathBuf {
    std::env::var_os("CARGO_TARGET_DIR").map_or_else(|| root.join("target"), PathBuf::from)
}

fn root() -> Result<PathBuf, String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    root.canonicalize().map_err(|e| format!("{}: {e}", root.display()))
}

/// Formatting and clippy, then the tests of what changed (and, `since` a ref, what the branch
/// changed since it left it), or (`all`) every test and a build; each step said with its time, the
/// first to fail ending it.
fn run_check(all: bool, since: Option<&str>) -> Result<(), String> {
    let root = root()?;
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let step = |label: &str, args: &[&str]| -> Result<(), String> {
        println!("check: {label}");
        let started = Instant::now();
        let ran = Command::new(&cargo).current_dir(&root).args(args).status().map_err(|e| format!("cargo: {e}"))?;
        let took = started.elapsed().as_secs_f32();
        if !ran.success() {
            return Err(format!("{label} failed, {took:.1}s"));
        }
        println!("check: {label}: ok, {took:.1}s");
        Ok(())
    };
    // Its tests inherit it: never a check failed by where it ran. Not raised is said, not fatal.
    match xtask::limits::raise_open_files() {
        Ok(Some((from, to))) => println!("check: open files limit raised from {from} to {to} for the tests"),
        Ok(None) => {}
        Err(why) => println!("check: {why}; the tests may fail with `Too many open files`"),
    }
    step("fmt", &["fmt", "--check"])?;
    step("clippy", &["clippy", "--workspace", "--all-targets", "--locked", "--", "-D", "warnings"])?;
    if all {
        step("every test", &["test", "--workspace", "--locked"])?;
        return step("build", &["build", "--workspace", "--locked"]);
    }
    let status = git(&root, &["status", "--porcelain", "-z", "--untracked-files=all"])?;
    let changed = match since {
        Some(base) => {
            check::changed_since(&git(&root, &["diff", "--name-only", "-z", &format!("{base}...HEAD")])?, &status)
        }
        None => check::changed(&status),
    };
    let changed: Vec<&str> = changed.iter().map(String::as_str).collect();
    let runs = check::plan(&changed, &packages(&root));
    if runs.is_empty() {
        println!("check: no tests: nothing a test covers changed");
    }
    for run in runs {
        let mut args = vec!["test", "--locked"];
        args.extend(run.args.iter().map(String::as_str));
        step(&format!("test {}", run.args.join(" ")), &args)?;
    }
    Ok(())
}

/// `cargo xtask check --budgets`: each budget test, in optimized code, given room for the work
/// around it (`check::BUDGET_FACTOR`).
fn run_budgets() -> Result<(), String> {
    let root = root()?;
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    for (label, args) in check::BUDGETS {
        println!("check: {label}");
        let started = Instant::now();
        let ran = Command::new(&cargo)
            .current_dir(&root)
            .arg("test")
            .args(args)
            .env("OYEZ_BUDGET_FACTOR", check::BUDGET_FACTOR)
            .status()
            .map_err(|e| format!("cargo: {e}"))?;
        let took = started.elapsed().as_secs_f32();
        if !ran.success() {
            return Err(format!("{label} failed, {took:.1}s"));
        }
        println!("check: {label}: ok, {took:.1}s");
    }
    Ok(())
}

/// What `git <args>` says in `root`. Never a failed one read as nothing changed: that would pass
/// untested.
fn git(root: &Path, args: &[&str]) -> Result<String, String> {
    let out = Command::new("git").current_dir(root).args(args).output().map_err(|e| format!("git: {e}"))?;
    if !out.status.success() {
        return Err(format!("git {} failed: {}", args[0], String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// The workspace's crates: each folder under `crates/`, its package's name, whether it has a
/// library.
fn packages(root: &Path) -> Vec<check::Package> {
    let Ok(dirs) = std::fs::read_dir(root.join("crates")) else { return Vec::new() };
    let mut packages: Vec<check::Package> = dirs
        .flatten()
        .filter_map(|dir| {
            let manifest = std::fs::read_to_string(dir.path().join("Cargo.toml")).ok()?;
            let name = manifest.lines().find_map(|line| line.trim().strip_prefix("name = "))?.trim_matches('"');
            Some(check::Package {
                dir: dir.file_name().to_string_lossy().into_owned(),
                name: name.to_string(),
                lib: dir.path().join("src/lib.rs").exists(),
            })
        })
        .collect();
    packages.sort_by(|a, b| a.name.cmp(&b.name));
    packages
}

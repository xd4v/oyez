# Signing, notarization, the DMG and the cask: plan

- **Status:** built, not yet published. `cargo xtask release` makes the signed, notarized DMG
  (steps 1 to 5, `crates/xtask/src/release.rs`); `--publish` (step 6) is built and waits on the
  tap repository (`oyez-sh/homebrew-tap`, to make with David) and on `app-updates` in main, so
  the first public build says when a newer one is out. Asked by David, 12 December 2026,
  the Apple Developer account bought. M6.1, decisions.md §14.
- **Why:** an ad-hoc signed `oyez.app` opens on someone else's Mac only through System Settings'
  "Open Anyway", and asks for every permission again after each build. Signed with a Developer
  ID and notarized, it opens with a double-click, keeps its permissions across updates, and is
  what Homebrew and the DMG can install for anyone (M6.2, `app-updates`, says when one is out).

## What it is

`cargo xtask release` (our own, beside `bundle` and `install`), dry run by default. It first
reads the version's entry in `CHANGELOG.md` and refuses one missing or without a headline (its
first line, what the what's-new banner says):

1. **Build** `oyez` and `oyez-app` in release, for Apple silicon and Intel, joined with `lipo`
   into one universal binary each (call 3).
2. **Bundle** as `xtask bundle` does, with the release's identifier (call 1) and the version
   from the workspace, which `release` refuses at `0.0.0`.
3. **Sign** with the Developer ID Application certificate in the login keychain, hardened
   runtime on (`codesign --options runtime --timestamp`): `Contents/MacOS/oyez` first, then
   the app. No entitlements: oyez is not sandboxed, loads no one else's library and needs no
   JIT (GPUI's runtime shaders are Metal's, not ours). Verified with
   `codesign --verify --strict`; Gatekeeper's verdict (`spctl --assess`) once it is notarized.
4. **Notarize the app** (`xcrun notarytool submit --wait`, a zip of it), then **staple** it
   (`xcrun stapler staple`), so the app itself carries its ticket: a copy dragged out of the DMG
   opens offline.
5. **The DMG** with `hdiutil`: the app and a link to `/Applications`, compressed (ULFO), signed,
   notarized and stapled in its turn. Named `oyez.dmg` for every version (the version is in the
   release's tag), so `github.com/xd4v/oyez/releases/latest/download/oyez.dmg` always serves the
   newest: the site's download button never changes.
6. **Publish** (`--publish`): only from `main` as GitHub has it, nothing uncommitted, a version
   not released already, so every DMG traces to its commit. It builds, says what it will publish
   and asks. Then a **draft** GitHub Release `v<version>` on `xd4v/oyez`, tagged on the commit
   built, its notes the changelog entry, the commit and the SHA-256; the DMG is **downloaded
   back** and its SHA-256, staple and Gatekeeper's verdict checked on that copy; only then is the
   release published as the latest, so `releases/latest` never points at a broken DMG. A draft
   whose upload or check failed is deleted, so the next run is not told it is released. Then the
   cask's version and checksum in the tap (call 5). Last, one commit to `oyez-site`: the
   release's notes page (`src/content/docs/releases/<version>.md`, the docs' Releases section,
   `oyez.sh/docs/releases/<version>`) and `public/releases/latest.txt`, so one deploy serves both.
   The feed is signed with the key in the login Keychain, `oyez feed key` (backup on David's
   Drive, `docs/plans/app-updates.md`), given to `openssl` on its stdin, never written to disk,
   and checked before it goes up as the app reads it (`core::updates::read`, the app's own
   `FEED_KEYS`). Only for a release out with its DMG: the feed never names one before its
   download and cask exist. `cargo xtask release --feed` does this step alone, for a release
   already out. The DMG is the only artifact.

A failed step stops the release and says which and why (notarytool's log for a rejection).
Nothing is uploaded until every check has passed.

**Secrets never in the repo:** the certificate and its private key stay in the login keychain
(and a backup as a `.p12`: the file in David's Google Drive, its password in Apple's Passwords,
apart); notarization reads a profile saved once in the keychain
(`xcrun notarytool store-credentials oyez`), made from an App Store Connect API key.

## Its calls (David)

1. **The bundle identifier, for good**: changing it later loses settings, permissions and
   updates. **`sh.oyez.app`**, from `oyez.sh` (bought, David, 12 December 2026); it becomes
   final with the first signed build, so it can still change until then. The development bundle
   keeps `local.oyez.dev`, so both sit side by side.
2. **Apple's own tools, not `rcodesign` and `cargo-packager`** (settled, David, 12 December
   2026, §14 amended; Linux is not for now): `codesign`,
   `notarytool`, `stapler` and `hdiutil` are already on this Mac with the Command Line Tools,
   still without Xcode. They read the certificate from the keychain, add no dependency, and are
   what Apple fixes first. `rcodesign` only earns its place if releases are ever built on Linux
   CI; `cargo-packager` would replace `xtask bundle`, which already does exactly what we need.
3. **Universal, Apple silicon and Intel** (settled, David, 12 December 2026): one download for every Mac that runs macOS 10.15.7 or
   later, at the cost of a second compile per release (`rustup target add x86_64-apple-darwin`).
   The Intel half is checked here under Rosetta (`arch -x86_64`). Suggested yes: a developer on
   an Intel Mac who gets "this app is not supported" does not come back.
4. **The first version is `0.1.0`**, and the first *public* release waits on `app-updates`
   (its first slice: the update check, its status bar line and its update action, built into
   the bundle), so no one is stranded on a build that never says a newer one is out. Signed
   builds for David and friends can come before it, as private betas installed by hand.
5. **The cask: our own tap first** (settled, David, 12 December 2026). Homebrew's main cask
   repository takes apps with a following (stars, users); until then the tap
   `github.com/oyez-sh/homebrew-tap`, `Casks/oyez.rb`, installed with
   `brew install --cask oyez-sh/tap/oyez`. David owns the organization `oyez-sh`. The site
   says that line, not `brew install --cask oyez`, until the main repository takes it. The
   cask leaves `auto_updates` out (false), so `brew outdated` and `brew upgrade` see oyez, and
   never says `uninstall quit:`, which would make Homebrew quit oyez, and every agent in it, to
   upgrade (M6.2). It needs macOS 10.15 (`depends_on macos: ">= :catalina"`) and puts the
   `oyez` command on Homebrew users' `PATH` (`binary`).

## David's part, once (only the account holder can)

**Done, 12 December 2026**, checked from the terminal: `security find-identity -v -p codesigning`
lists one valid `Developer ID Application: David Baussart (3H…)`, and `xcrun notarytool history
--keychain-profile oyez` answers. The certificate carries David's own name, not the SASU's: the
account seems enrolled as an Individual. If it is converted to an Organization (Apple Developer
Support, with the D-U-N-S number; the team ID stays), step 1 is made again in the SASU's name.
Apps signed before keep opening.

1. **The Developer ID Application certificate**: developer.apple.com › Certificates › `+` ›
   Developer ID Application (the G2 sub-authority). It asks for a signing request: Keychain
   Access › Certificate Assistant › Request a Certificate From a Certificate Authority, saved to
   disk. Download the `.cer` and double-click it into the login keychain. Then export it with its
   key as a `.p12`, kept apart from its password: lose that key and you must make a new
   certificate (the old one revoked; apps it signed keep opening).
2. **Apple's intermediate certificate** "Developer ID - G2" from apple.com/certificateauthority,
   double-clicked into the keychain (Xcode would install it; the Command Line Tools do not).
   `security find-identity -v -p codesigning` then lists
   `Developer ID Application: <the account's name> (<team ID>)`.
3. **An App Store Connect API key** for notarization: appstoreconnect.apple.com › Users and
   Access › Integrations › Team Keys, role Developer. Download the `.p8` (once only), note its
   Key ID and Issuer ID, then run `xcrun notarytool store-credentials oyez --key <p8> --key-id
   <id> --issuer <issuer>`. The keychain then holds it, so the `.p8` is deleted, not kept: a lost
   one is revoked and made again.

## Done when

A DMG from `cargo xtask release` opens with a double-click on a Mac that has never seen oyez
(a fresh user account, downloaded through a browser so it is quarantined): no warning beyond
macOS's "downloaded from the Internet" prompt, notifications ask once and keep their answer
across an update, the `oyez` inside runs agents' hooks, and `spctl --assess --type open
--context context:primary-signature` accepts the DMG. The same on Intel (Rosetta here). Then
`brew install --cask` installs it from the tap.

## To know

- The `oyez` command inside the bundle is signed with it; a symlink to it (`/usr/local/bin`)
  keeps working across updates because the path inside the bundle does not change.
- Hardened runtime strips `DYLD_*` variables from oyez itself, not from what its panes start:
  shells and agents run as before. To check, not assume: panes, hooks, notifications and the
  socket under the signed build, before calling it done.
- Settings' connected agents point at the `oyez` of the build that connected them; the first
  signed install asks to reconnect once, as the development bundle does (`dev-bundle.md`).
- The release and the development bundle are both `oyez.app`, with one folder and one socket:
  installing one in `/Applications` replaces the other there (`xtask install` and the DMG alike).
  Run one at a time.
- Built in `target/universal/release/`: the DMG, `oyez.dmg`, with its SHA-256 said at the
  end. The version is the workspace's (`Cargo.toml`), refused at `0.0.0`; `0.1.0` since
  12 December 2026.

# Releasing oyez

How a task becomes oyez on users' Macs, in one page. Drafted with David on 13 December 2026
(the `release-workflow` task).

```
task/<id>        its own worktree, an agent at work
  -> review      the agent runs the quality check, reports in ## Implementation
  -> done        you sign off: main brought in, checked, fast-forwarded, pushed,
                 installed in your /Applications
main             every landing checked, pushed, and running on your Mac
  -> releases    `cargo xtask release --new`: a card for the next version
     ongoing     its agent sets the version, drafts the notes, writes the version's samples
     review      every test, the budgets, the DMG signed and notarized, the upgrade checks
     released    you sign off: it lands like any task, then publishes; the checks after
users' oyez      `oyez 0.2 is out · update` (the signed feed), then the headline once
```

## Landing and releasing

- **Every task lands on `main`; a push is never a release.** Your sign-off is the review, and
  you are the tip build: every landing runs on your Mac before any user gets it.
- **Releases come in batches, by content.** A minor when something landed worth the banner, at
  most one a week; a patch any time a regression matters. Never right after a landing: `main`
  runs on your Mac for a while first. No fixed day: a train ships on days with nothing to say.
- **A release is built on your Mac**, where the Developer ID certificate and the notary key are.
  Not on GitHub's runners: the certificate in their secrets is a risk we do not need.

## The `releases` board

- Columns `ongoing`, `review`, `released`. One card per version: id `v0-2-0` (branch
  `task/v0-2-0`), titled by its headline once written (`oyez 0.2.0` until then), so the board
  reads as the release history. 0.1.0 is its first card.
- **`cargo xtask release --new [minor|patch]`** makes the card and starts it. It suggests minor
  when a `feat:` commit landed since the last tag, else patch; you confirm or overrule.
- **What a release holds is git's answer:** the tasks whose branch is in `main` and was not in
  the last tag (`git branch --list 'task/*' --merged main --no-merged v0.1.0`), done on the oyez
  board, with code changed. The card's `## Spec` lists them, so the vault keeps the record.
  Which release shipped a task: `git tag --contains task/<id>`.
- **Its change is the version and its notes:** `version` in `Cargo.toml`, the `CHANGELOG.md`
  entry with its headline, and the version's samples (below). Its agent drafts the notes from
  the tasks' titles and `## Implementation`, not the commits: what a user would feel, grouped,
  nothing for refactors. You read and edit them in the diff. No changelog line is written as a
  task lands.

## Its hooks (`releases/board.yml`)

- **review:** `cargo xtask check --all`, the budget tests, `cargo xtask release` (built, signed,
  notarized, nothing sent), and the upgrade checks below. Nothing reaches your sign-off that
  Apple or an upgrade would refuse.
- **released:** the oyez board's landing (main brought in, checked, fast-forwarded, pushed), then
  `cargo xtask release --publish --yes`: moving the card is your yes. The DMG made in review is
  published when it was made from this commit, made again only when `main` moved. Then the
  checks after publishing.

## Upgrades, checked without hands

- **New reads old, on every test run:** `crates/core/tests/from/<version>/` holds what each
  release wrote (`settings.json`, a vault, `.oyez/`, the agent config oyez writes), made by that
  version's own code at its release, never edited. Today's code must read every folder: a user
  may jump from 0.1.0 to 0.5.0. A format that changes keeps its `schema` number and reads its
  old form (as `settings.json` reads schema 1).
- **Old reads new, at each release:** every released version's `oyez` (its DMG downloaded once
  and kept) reads the new version's vault (`oyez check`, `task list`) and moves a task, changing
  its `status:` line and nothing else, the new keys kept.
- **Vault files only grow.** Teammates share a vault on different versions: a new key, section
  or option is fine; an existing key never changes its meaning. `settings.json` and `.oyez/` are
  one Mac's and may change, with their schema.
- **Agents' hooks:** the hook command the last release's `oyez` writes into an agent's config
  reaches the new `oyez`.
- **Permissions:** the new app's designated requirement (`codesign -d -r-`) is the last
  release's, what macOS keeps permissions by.
- **After publishing:** `brew fetch --cask` gets the release through the tap and its checksum
  holds; the live `oyez.sh/releases/latest.txt` verifies with the keys the last release holds
  and names this version. A failure here cannot unpublish: it is said in coral, and the fix is
  a patch.

## Versions

Semantic, `MAJOR.MINOR.PATCH`. The contract is oyez's files and commands: the vault's formats,
`oyez` and its `--json`, the MCP tools, hooks' environment. Patch: fixes only. Minor: something
a user would feel; in `0.x` it may also change the contract, its migration running on its own.
`1.0.0` is the day the contract is promised stable.

## A bad release

Nothing is pulled back from a Mac: the app never downloads code itself. The fix is a patch,
released the same way; `main` is releasable at all times because only signed-off, checked work
lands on it.

## Open

- What `latest.txt` and the cask say between a bad release and its patch.
- A nightly full test run: not until a release finds a break a week old.

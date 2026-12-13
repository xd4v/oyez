# Releasing oyez

How a task becomes oyez on users' Macs, in one page. Agreed with David on 13 December 2026
(the `release-workflow` task); built the same day.

```
task/<id>        its own worktree, an agent at work
  -> review      the agent runs the quality check, reports in ## Implementation
  -> done        you sign off: main brought in, checked, fast-forwarded, pushed,
                 installed in your /Applications
main             every landing checked, pushed, and running on your Mac
  -> releases    `cargo xtask release --new`: a card for the next version
     ongoing     its agent sets the version, drafts the notes, writes the version's samples
     review      every test, the budgets, the DMG signed and notarized, the upgrade checks
     released    you sign off: it lands like any task, publishes, then checks what users get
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
- **`cargo xtask release --new [minor|patch]`** makes the card in `ongoing` (`xtask/src/next.rs`).
  Minor when a `feat` commit landed since the last tag, else patch; the word overrules it. Its
  spec lists what it holds and what its agent does.
- **What a release holds is git's answer:** the tasks whose branch is in `main` and was not in
  the last tag (`git branch --list 'task/*' --merged main --no-merged v0.1.0`), done on their
  board (a task just started has a branch that is only main as it was). The card's `## Spec`
  lists them, so the vault keeps the record. Which release shipped a task:
  `git tag --contains task/<id>`.
- **Its change is the version, its notes and its samples:** `version` in `Cargo.toml`, the
  `CHANGELOG.md` entry, and `cargo xtask release --samples` (below), which `cargo xtask release`
  refuses to go without. Its agent drafts the notes from the tasks' titles and `## Implementation`,
  not the commits: what a user would feel, grouped, nothing for refactors. You read and edit them
  in the diff. No changelog line is written as a task lands.
- **Its headline is at most 140 characters** (`oyez-update-hover`): the update card under the
  status bar lists each release since yours by it, the banner says it, a board card cuts it at two
  lines, its notes page's description at a word.

## Its hooks (`releases/board.yml`)

- **review:** `cargo xtask check --all`, `cargo xtask check --budgets` (the budget tests, listed
  once in `xtask/src/check.rs`, which CI runs too), `cargo xtask release` (built, signed,
  notarized, nothing sent) and `cargo xtask release --upgrades`. Nothing reaches your sign-off
  that Apple or an upgrade would refuse; a failing one takes the card back to ongoing.
- **released:** the oyez board's landing (main brought in, checked, fast-forwarded, pushed), then
  `cargo xtask release --publish --yes`: moving the card is your yes. The DMG made in review is
  published when it was made from this commit (`target/universal/release/made.txt`), made again
  only when `main` moved. Then `cargo xtask release --published`, a step of its own so a retry
  runs only it.
- A card made in `released` (0.1.0's, by hand) runs nothing: hooks run when a task moves into a
  column, never when it is made there.

## Upgrades, checked without hands

- **New reads old, on every test run:** `crates/core/tests/from/<version>/` holds what each
  release wrote (`settings.json`, the clones, every file of `.oyez/`, a task, `board.yml`,
  `repos.yml`, the agents' configs as connecting writes them), made by that version's own code at
  its release (`cargo xtask release --samples`, `core::samples`), never edited. Today's code must
  read every folder (`core/tests/samples.rs`): a user may jump from 0.1.0 to 0.5.0. A value added
  to the samples later is written into `samples::expected_from` with the version that added it,
  so that function is the history of what oyez writes. A format that changes keeps its `schema`
  number and reads its old form (as `settings.json` reads schema 1). Any change to core's code
  runs it on landing too.
- **Old reads new, at each release** (`--upgrades`): every released version's `oyez`, from its
  DMG downloaded once into `~/Library/Caches/oyez-release/`, reads the new version's samples
  (`oyez check`, `task list`) and moves the task, its `status:` line alone changed, the keys it
  does not know kept; in a home of its own.
- **Vault files only grow.** Teammates share a vault on different versions: a new key, section
  or option is fine; an existing key never changes its meaning. `settings.json` and `.oyez/` are
  one Mac's and may change, with their schema.
- **Agents' hooks, on every test run:** each hook command every release wrote into Claude
  Code's and Codex's configs runs in today's `oyez` without a word (`cli/tests/hooks_from_past.rs`);
  any change to the CLI's code runs it on landing too. pi's extension is code, not commands: not
  checked this way yet.
- **Permissions** (`--upgrades`): the new app's designated requirement (`codesign -d -r-`) is the
  last release's, what macOS keeps permissions by.
- **After publishing** (`--published`): the cask's download URL and the latest download serve the
  DMG made, by its SHA-256 as Homebrew checks it; the live `oyez.sh/releases/latest.txt` verifies
  with the app's keys and names this version, waited for up to 5 minutes while the site deploys.
  A failure here cannot unpublish: the card goes back to review saying it, and the fix is a
  patch.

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

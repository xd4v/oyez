# Security audit before 0.1.0, 13 December 2026

- **Status:** findings 1 to 7 fixed test-first (`7c5f2dc` to `8cc977f`). Finding 8: `SECURITY.md`
  written; the GitHub settings wait on David. Three follow-ups do not block 0.1.0, each a task.
- **Scope:** one pass over everything someone who is not you can reach: what panes print, the
  local socket, the MCP server, hooks and setup commands, the files oyez writes, the update check,
  secrets, the repo and the release, the dependencies. The question for each: can they make oyez
  run a command, read or leak a secret, write outside the vault, or show something that
  impersonates oyez's own words? `terminal-output-security` is area 1 here; its verdicts are in
  this note.
- **Out of scope** (David, 13 December 2026): links in the markdown preview; a teammate's vault
  over git (people who trust each other; `hook_trust` covers a taken-over account). Malware
  running as you (decisions.md §10, "A pane proves it is one").
- **Rules:** every fix is built test-first (CLAUDE.md, red/green): a test that feeds the hostile
  input and fails, then the fix. One behaviour per commit.

## State at the time of the audit

- At `5aeaf72`: `cargo test --workspace` 1625 passed, 0 failed, 9 ignored; `cargo clippy
  --workspace --all-targets` no warnings.
- Tools, run as tools and not added as dependencies: `gitleaks` 8.30.1, `cargo-audit` 0.23.0,
  `codesign`, `spctl`, `stapler`, `gh`.
- Each finding was shown before it was fixed: 1 by two clones and a bare remote, 7 by `cargo
  audit`, the others by the failing test named in their line.

## Findings, most severe first

| # | Finding | Severity | Where it stands |
|---|---|---|---|
| 1 | A pull or a clone can bring `.oyez/`: hooks trusted for you, commands a space types on reopening | high | fixed, `7c5f2dc` |
| 2 | ⌘-click on a folder that is an app launches it | high | fixed, `dc405d7` |
| 3 | A `status` from outside oyez can leave a command oyez types later | medium | fixed, `89cba53` |
| 4 | A link a program prints (OSC 8) opens any kind of address, unseen | medium | fixed, `dc405d7` |
| 5 | The file reader reads a pipe or a device without end | low | fixed, `4caba1e` |
| 6 | Words from a hook, an agent or output are shown with control and direction characters | low | fixed, `4232330` |
| 7 | `serde_json` 1.0.154: three RustSec advisories | low | fixed, `8cc977f` |
| 8 | The repo: no `SECURITY.md`; private reporting and Dependabot alerts off | low | `SECURITY.md` written; settings wait on David |

Not blocking 0.1.0, each its own task: an `https` link that says one thing and goes to another is
said before the click (`link-says-where-it-goes`, needs a drawing); `main`
protected, CI actions pinned by hash, the unmaintained crates watched (`repo-hardening`).

### 1. A pull or a clone can bring `.oyez/` (high)

- **Who:** anyone who can push to the vault's remote: a teammate's taken-over account, the case
  `hook_trust` is there for.
- **What:** `.oyez/` ignores itself (`.oyez/.gitignore` holds `*`), which stops *you* adding it,
  not a commit that holds `.oyez/hooks-trusted.json` (`git add -f`). Git takes an ignored file
  for one it may overwrite, so `sync::run`'s merge replaced yours without a word (shown with two
  clones and a bare remote). With a hook in `board.yml` in the same commit, the next move into
  that column ran it unasked. `.oyez/spaces/<task>.json` came the same way, and its `resume` is
  typed into a shell when the space reopens. Two more doors: `.OYEZ/` (a Mac's disk ignores case)
  and `.atelier/` (carried into `.oyez/` at launch).
- **Fix:** sync never merges a remote whose tree holds `.oyez/` or `.atelier/`, in any case, and
  says so in the status bar, naming the folder as git has it and how to remove it; a vault whose
  own branch holds it syncs nothing until it is removed. Cloning a vault that holds it is refused
  like a folder that is no vault. What git cannot say of a commit stops the sync, never reads as
  "nothing there". `a_remote_that_holds_oyez_s_state_is_never_merged`,
  `a_remote_that_holds_oyez_s_state_under_another_name_is_never_merged`,
  `a_vault_whose_own_branch_holds_oyez_s_state_says_so_until_it_is_removed`,
  `a_team_s_vault_that_holds_oyez_s_state_is_not_cloned`,
  `what_git_cannot_say_of_a_commit_is_an_error_never_nothing_held`.
- **Opened** (`state-in-git-on-open`): a vault cloned by hand with `.oyez/` in git was read as it
  was until its first sync. Now, while the vault's `HEAD` holds oyez's state
  (`sync::holds_state`), what you trusted and the saved spaces are neither read nor written: a
  move asks about every hook and says why, a space opens fresh and says why in its header, and
  `.atelier/` is not carried into `.oyez/` (carried, it would be untracked, and taken once git let
  it go). The way out is `git rm -rf`, not `-r`: oyez may have changed a file there since, and
  git then suggests `--cached`, which leaves the files on disk to be taken once removed. Outside
  git and before a first commit, state is read as before; what git cannot say refuses.
  `a_vault_whose_git_holds_oyez_s_state_trusts_nothing_of_it_until_it_is_removed`,
  `a_vault_whose_git_holds_oyez_s_state_reopens_no_saved_space_and_writes_none`,
  `a_vault_whose_git_holds_oyez_s_state_under_another_name_takes_none_of_it`,
  `atelier_s_state_that_git_holds_is_never_carried_into_oyez_s`,
  `what_git_cannot_say_of_the_vault_takes_nothing_either`.
- **Left:** removed off script (`git rm --cached`), its files stay on disk and are taken once the
  removal is committed; oyez cannot tell them from yours. The display-only state (check results,
  what you looked at) is still read while git holds it: nothing in it runs.

### 2. ⌘-click on a folder that is an app launches it (high)

- **Who:** whatever prints in a pane (a build, a `cat`, an agent), or a file shown in the reader.
- **What:** a path under the pointer that was a folder went to `open -- <path>`. An app is a
  folder: `open Foo.app` launches it. A repo you cloned can hold one, unquarantined, and a printed
  link can say `README.md` and point at it. A `FILE://` or `file:/` URL (not lowercase, or one
  slash) was not taken for a file and went to macOS as an address, which launches the app too.
- **Fix:** a folder macOS may run (its name has an extension, or it holds `Contents/Info.plist`)
  is shown selected in Finder, never opened. A `file:` URL in any case is a file here or nothing.
  `a_folder_macos_would_run_is_a_package_and_never_opens`,
  `a_file_url_however_written_is_a_path_here_or_nothing`.

### 3. A `status` from outside can leave a command oyez types later (medium)

- **Who:** a process of yours that is not in one of oyez's panes: what the pane secret is there to
  stop (decisions.md §10, "a less trusted app borrowing oyez's panes").
- **What:** `status` needs no secret (12 December: anyone can light a dot). But a status also
  carries `resume`, kept with the space and typed into the pane's shell when the space reopens; a
  template with no `{session}` is typed as it is (`agents::fill`). So a request with no secret,
  naming an open pane, ran a command at the next relaunch.
- **Fix:** what a status would have typed is kept only from the pane it names, proved by its
  secret (`callers::place`); the dot still lights.
  `what_a_status_would_have_typed_is_kept_only_from_its_own_pane`.

### 4. A link a program prints opens any kind of address, unseen (medium)

- **Who:** whatever prints in a pane.
- **What:** an OSC 8 link's address is the program's, its words anything else, and ⌘-click handed
  any address to macOS: `shortcuts://run-shortcut?…`, `x-apple.systempreferences:…`, another app's
  own scheme, under words that say `docs`.
- **Fix:** a link whose address is not on screen opens only the web (`http`, `https`) or a file
  here; otherwise the words under it are read as any text is. An address written out in full
  still opens as written: you read it before the click.
  `a_program_s_link_opens_only_the_web_or_a_file_since_its_address_is_not_on_screen`.
- **Left** (`link-says-where-it-goes`): an `https` link can still say one thing and go to
  another; the browser then shows where it went.

### 5. The reader reads a pipe or a device without end (low)

- **Who:** an agent (MCP `open_file`, which never asks), or a ⌘-click on a printed `/dev/zero`.
- **What:** `reader::read` checked the size `metadata` gives, 0 for a pipe or a device, then read
  all of it: a thread waiting on a pipe for ever, or memory growing until the app dies.
- **Fix:** only a regular file is read; anything else is "it is not a file".
  `only_a_file_is_read_never_a_pipe_or_a_device_that_has_no_end`.

### 6. Words from outside shown with control and direction characters (low)

- **Who:** whatever prints in a pane (the command line of an OSC 133 mark), an agent's hook (its
  `harness`, `message`, `command`), an agent (the `name` of `run` and `open_pane`).
- **What:** these reached a pane's header, a card and macOS banners as they came. Nothing ran,
  but a right-to-left override or a line break could make a banner read as oyez's own words.
- **Fix:** `words::shown` makes each control character a space and drops the marks that turn
  direction (U+202A to U+202E, U+2066 to U+2069, U+200E, U+200F, U+061C), where the words come in
  (the protocol, the mark). What is typed (a session, a resume line) is never rewritten.
  `words_shown_keep_their_letters_and_lose_what_moves_or_turns_them`,
  `words_from_outside_reach_the_screen_without_controls_or_direction_marks`,
  `a_printed_command_line_shows_without_controls_or_direction_marks`.

### 7. `serde_json` 1.0.154 (low)

RUSTSEC-2026-0650 (a deep `Value` overflows the stack), -0649, -0659. It is GPUI's and its
components' dependency; oyez parses all outside input (the socket, task files, state, the feed)
with its own `core::json`, bounded in depth (`MAX_DEPTH` 64), so none of it reached
`serde_json`. Bumped all the same, to 1.0.157, with `serde` 1.0.230 (1.0.229 was yanked).
`cargo audit` now finds no vulnerability.

### 8. The repo (low)

Secret scanning and push protection are on. `SECURITY.md` now says how to report privately.
Waiting on David, as they change the public repo: turn on private vulnerability reporting (which
`SECURITY.md` points to) and Dependabot alerts.

## Area by area

### 1. What panes print (`terminal-output-security`)

Controlled by: any program in a pane, any file it prints, anything an agent reads aloud.

- **Replies to the program.** Safe. oyez writes back only what alacritty answers a query with,
  and each answer is numbers in a fixed form (device status, cursor position, mode reports,
  keyboard flags, text area size, a colour as `rgb:` hex), read in `alacritty_terminal` 0.26.0
  `term/mod.rs`. A title is never reported back. `keys::honest_reply` only narrows the keyboard
  flags. `nothing_a_program_prints_comes_back_as_typing` sets a title and the clipboard to a
  command, asks for both, and sees neither come back.
- **Clipboard.** Safe. `ClipboardStore` and `ClipboardLoad` (OSC 52) are ignored: a program can
  neither set nor read it (same test). Files pasted with ⌘V go in as their paths, each one shell
  word (`pasted::line`).
- **Bracketed paste.** Safe. `keys::paste` drops every escape byte from the clipboard, so a pasted
  `ESC [201~` cannot end the paste: `a_bracketed_paste_is_wrapped_and_cannot_break_out`. A program
  that did not ask for bracketed paste gets the lines as typed, as in every terminal.
- **Links.** Findings 2 and 4.
- **Images.** Safe. An upload stops at 16 MB, a pane's images at 64 MB, placements at 4096, a
  decoded image at 64 MiB; only a PNG sent in the command is taken; answers are a number and fixed
  words. `an_upload_past_its_bound_is_dropped_and_still_taken_out`,
  `a_pane_keeps_its_images_and_placements_bounded_the_oldest_going_first`,
  `what_cannot_be_drawn_is_refused_out_loud_unless_asked_to_be_quiet`.
- **Shell marks (OSC 133, OSC 7).** Safe: a forged mark mislabels, nothing more. A mark is at
  most 16 KiB (`a_long_command_line_is_cut_and_flagged`). A forged prompt mark makes ⌘K send one
  fixed key (`CLEAR_KEY`), on your keypress only. A forged folder titles a tab, resolves a
  relative path under the pointer, and is where the next pane starts only if it is a folder
  (`folder_for_new`); starting there runs nothing. The command line a mark carries: finding 6.
- **Titles and what is shown elsewhere.** The title a program sets is kept and never shown.
  Finding 6 for the rest.

### 2. The local socket and its callers

Controlled by: any process running as you (another user is refused: the folder is `0700`, the peer
checked with `getpeereid`).

- A request with no secret, or a wrong one, that types, runs, opens or closes is refused before
  the UI hears of it:
  `a_request_that_acts_claiming_a_pane_without_its_secret_is_refused_before_the_ui`. With one,
  its pane is the secret's, never the one named:
  `a_request_with_a_secret_this_app_handed_out_reaches_the_ui_from_its_pane_until_it_closes`.
- Another vault: a request goes to the vault it names or is refused
  (`a_request_goes_to_the_vault_it_names_or_the_only_one`); a secret acts beside its pane only in
  its own vault and task (`Origin::pane_in`).
- Bounds: a request's length, 32 connections, 5 s to ask (`an_over_long_request_is_refused`,
  `too_many_connections_at_once_are_answered_busy_at_once`).
- The secret: 128 bits from the OS, in memory only, compared without an early exit, `Secret(..)`
  when printed. It is in a pane's environment and nowhere on disk: a saved space does not hold
  it, Codex's config names the variable (`env_vars`), not its value. Hooks never inherit a pane's
  (`88c215b`).
- **Finding 3.**
- Accepted (12 December): `read_pane`, `wait_for_exit` and `status` answer any process of yours.
  Reading a pane reads what it showed, secrets included; that process could read your files
  anyway.

### 3. The MCP server

Controlled by: an agent, and whatever text it read (a web page, an issue, a file).

- The live tools act on the agent's own task (`TASK_ID`) and beside its own pane (its secret);
  only `open_space` names another task. `run`, `open_pane`, `close_pane` and `open_space` are asked
  about by the harness like its own shell commands; without the secret they are refused. A `run`
  is one line with no control character (`runs::check_command`). A line to the server is at most
  4 MiB.
- Trusted without asking: the task tools (they change task files, which git keeps, on any board of
  the vault: by design), `read_pane`, `wait_for_exit`, `open_file`. `open_file` only shows a file
  to you; finding 5 was its one way to hurt.
- A task tool never writes outside `boards/`: ids and board names are checked (`TaskId::parse`
  refuses `/`, a leading `.`, control characters; a board is a slug; a field's key is
  `[A-Za-z0-9_-]+`). `repos:` an agent writes is normalized and cloned only when you ask, into a
  folder you pick, after `--` (`a_repo_that_looks_like_an_option_is_never_one`; git itself refuses
  `ext::` and a host starting with `-`, checked against git 2.56).
- A move by an agent runs a hook only if you trusted it as written; else you are asked, and the
  agent is told so (`hooks_note`).
- Accepted: an agent allowed to write files where it runs can write the vault's too (`board.yml`,
  `.oyez/`). What an agent may write is its harness's to bound, as it is for `~/.zshrc`.

### 4. Hooks and setup commands

Controlled by: whoever writes `board.yml` and `repos.yml` (you, a teammate, an agent).

- A hook runs once you trusted it as written, and a changed one asks again (`Trusted` matches the
  board, the column and the command exactly); setup lines the same, in the pane, and never where
  nothing can ask. Finding 1 was the way around it.
- With Settings › Boards "confirm hooks" off, hooks just run, a pulled one included: the setting
  says so, and it is on by default.
- Nothing is spliced into a hook's command: `TASK_ID`, `TASK_FILE`, `TASK_DIR`, `BOARD`, `REPO`
  are environment variables. What oyez fills in is one shell word (`quote::shell_word`): the
  `{session}` of a resume line, the profile folders in front of it, the file of `oyez link` (which
  also refuses `..` and absolute paths). A saved pane's first command is one lowercase word or
  nothing.
- `ssh` is run with `-T -o BatchMode=yes`, and never given a destination that starts with `-`
  (`ssh_destination`'s tests name `-oProxyCommand=`): it never prompts and never takes a new host
  key on its own.

### 5. Files oyez writes

- Vault writes are atomic, beside the file, and never leave `boards/` (area 3). Task folders are
  `<work>/<board>/<task>/<repo>`, each part checked; a repo's name has no `.` or `..` part; a clone
  never lands on an existing folder.
- Agents' configs: read first, backed up (0600, in a 0700 folder) before the first write, merged,
  written only if unchanged since read, undone to the very bytes
  (`connecting_and_disconnecting_gives_back_the_very_bytes`,
  `an_oyez_server_not_ours_is_left_alone_and_nothing_is_written`,
  `a_change_made_since_is_kept_and_only_ours_come_out`).
- Pane histories, which can hold what a pane showed, are in oyez's own folder, 0700 and 0600,
  never in the vault. Crash reports are local, ten kept, never sent. Pasted images are in the
  system's temporary folder, which is yours alone.
- Safe since finding 1 (git writing into `.oyez/`).

### 6. The update check

Safe. The feed is fetched over HTTPS only, at most 16 KiB and 20 s, and read again only if it is
within 16 KiB; its signature (ECDSA P-256, two keys in the app, checked by the system's Security
framework) is verified over the first line's exact bytes before any of it is read; its notes must
be on `https://oyez.sh/`; an older or equal version is never "out". Only its version is shown;
nothing from it is opened or run: updating is `brew upgrade --cask oyez` or GitHub's release page,
both constants. `a_feed_not_verified_is_refused_before_it_is_read`,
`a_feed_past_its_bound_is_not_read_at_all`, `a_release_linking_off_the_site_is_refused`,
`a_line_changed_or_signed_by_another_key_does_not`, `a_newer_release_is_out_and_never_an_older_one`.

### 7. Secrets kept or shown

- There is no command log any more (removed 5 December), so nothing to redact.
- `.oyez/` holds layouts, folders, resume lines, what you trusted, who a host greeted you as: no
  token, no output. It ignores itself, and since finding 1 git can bring nothing into it either.
- `oyez welcome`'s ssh: area 4.

### 8. The repo and the release

- **History:** `gitleaks git --log-opts="--all"` over 1021 commits: 23 hits, none a secret. 19 are
  a design tool's page key in `brand/**/*.dc.html` (`data-key`, no credential); 4 are test
  fixtures of the removed `redact.rs` and `signoff.rs`.
- **GitHub:** secret scanning and push protection on. Finding 8 for the rest.
- **The signed build** (`oyez.app` 0.1.0, 12 December): Developer ID
  `David Baussart (3HSSNU456Z)`, hardened runtime on both binaries, **no entitlements**
  (`codesign -d --entitlements -` prints none), timestamped, `codesign --verify --strict --deep`
  valid, `spctl`: accepted, Notarized Developer ID, stapled. The disk image is signed and accepted.
  `Info.plist` declares no URL scheme and asks for no permission. It was built before these fixes:
  the release to publish is built again from main once they are merged.

### 9. Dependencies

`cargo audit` after finding 7: no vulnerability. Seven warnings, none ours to fix now: `chrono`,
`instant`, `paste`, `ttf-parser`, `zbus_names`, `zvariant`, `zvariant_derive` unmaintained, all
GPUI's or its components'. No crate worth replacing today; `repo-hardening` keeps the watch.

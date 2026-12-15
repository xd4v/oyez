# What oyez says

Every message a person or an agent can read, in one place, to be judged as a set
(`decisions.md` §16 "Messages"). An error costs trust: oyez says one only when you have something
to do, says what happened in your words, then what to do.

Each message is listed as its code writes it (`{}` and `{name}` are what fills it in), then
where it shows and when, then an example as it reads. Its code writes it with `say!`; a test
(`crates/xtask/tests/messages.rs`) fails when a message is said and not listed here, listed and no
longer said, or holds what no message may (`worktree`, `rev-parse`, "left as it is", "failed to",
"error", "invalid", "unexpected", a home folder written out). `cargo xtask messages` lists what is
missing.

Where a message shows:

- **status bar**: the window's last line. Coral when you have something to do, grey when it only
  tells. One line.
- **sheet**: the footer of a sheet or a dialog (new task, add vault, first run, Settings).
- **pane**: a pane's header or its body (a diff, a file).
- **`oyez`**: the command line, on stderr; the sentence, then what a tool printed.
- **agent**: an MCP tool's answer or a refused request, read by an agent and often relayed to you.

## Task folders and copies

A task's folder holds a copy of each repo it names, on its branch. What oyez fixes by itself says
nothing: a copy put on another branch (yours or your agent's choice), an empty folder where a copy
goes (it becomes the copy), a copy whose clone moved (git is told where it went), a clone this Mac
knew and lost (it is a repo to link again), a clone already where a clone would go (it is linked),
this Mac's list of clones unreadable (those in your home are found again), a done task's copy that
would not go (tried again the next day).

- `The {name} folder in this task is not a copy of {repo}, so oyez left it alone. Move it away, then try again.`
  status bar, coral, in the task's space, with `try again`; the folder ⌘-click away. Something
  other than a copy of the repo is where its copy goes.
  > The skills folder in this task is not a copy of acme/skills, so oyez left it alone. Move it away, then try again.
- `This task has no copy of {repo}: its branch, {branch}, is checked out in the {name} folder. Switch that folder to another branch, then try again.`
  status bar, coral, in the task's space, with `try again`; the folder ⌘-click away. Git takes a
  branch in one place only, and the task's is checked out in your clone or another copy.
  > This task has no copy of acme/api: its branch, task/fix-auth, is checked out in the api folder. Switch that folder to another branch, then try again.
- `This task's copy of {repo} could not be made.`
  status bar, coral, in the task's space, with `try again` and `copy output` (what git printed).
  Git would not make the copy, for a reason oyez does not know.
  > This task's copy of acme/api could not be made.
- `This task's folder could not be made: {}.`
  status bar, coral, in the task's space, with `try again`. The disk refused it.
  > This task's folder could not be made: the disk is full.
- `` `{repo}` in this task's repos is not a repo's address: write it like github.com/acme/api. ``
  status bar, coral, in the task's space, with `try again`. The task file's `repos:` holds
  something that names no repo.
  > `api` in this task's repos is not a repo's address: write it like github.com/acme/api.
- `Task folders would go inside the {} repository, where its git would see them. Set OYEZ_WORK to a folder outside it, then open oyez again.`
  status bar, coral, in a task's space; the repository ⌘-click away. `OYEZ_WORK` (or the vault)
  sits inside a code repository.
  > Task folders would go inside the oyez repository, where its git would see them. Set OYEZ_WORK to a folder outside it, then open oyez again.
- `{} is not on this Mac`
  status bar, in the task's space, with `link a folder` and `clone`. A repo the task names has no
  clone here, and none was found in your home.
  > acme/api is not on this Mac
- `{} could not be cloned.`
  status bar, coral, in the task's space, with `copy output` (what git printed); `clone` stays
  beside the repo to try again. The clone you asked for did not finish.
  > acme/api could not be cloned.
- `` `{repo}` is not a repo's address, so there is nothing to clone. ``
  status bar, coral, in the task's space. Only from a hand-written `repos:` that slipped through.
  > `api` is not a repo's address, so there is nothing to clone.
- `There is already a folder named {name} there, and it is not this repo. Choose another place.`
  status bar, coral, in the task's space, after `clone`. The folder you chose to clone into holds
  one of that name.
  > There is already a folder named api there, and it is not this repo. Choose another place.
- `The {name} folder is a clone of {is}, not {short}. Choose a clone of {short}.`
  status bar, coral, in the task's space, after `link a folder`.
  > The api-old folder is a clone of acme/web, not acme/api. Choose a clone of acme/api.
- `The {name} folder is not a clone of {short}. Choose a clone of {short}.`
  status bar, coral, in the task's space, after `link a folder`: the folder has no git, or no
  remote.
  > The Downloads folder is not a clone of acme/api. Choose a clone of acme/api.
- `{short} could not be linked: this Mac's list of clones could not be saved.`
  status bar, coral, in the task's space, with `copy output`.
  > acme/api could not be linked: this Mac's list of clones could not be saved.
- `The {name} folder has no remote, so it has no address a task can name. Choose a clone of a repo online.`
  sheet (new task), after choosing a folder for its repo.
  > The notes folder has no remote, so it has no address a task can name. Choose a clone of a repo online.
- `The {name} folder's remote is {origin}, which is no address a task can name. Choose a clone of a repo online.`
  sheet (new task), after choosing a folder for its repo.
  > The api folder's remote is /Volumes/backup/api.git, which is no address a task can name. Choose a clone of a repo online.
- `{} is not on this Mac, so it has no copy to set up: link or clone it in the task's space.`
  `oyez setup`, in the task's first pane.
  > acme/api is not on this Mac, so it has no copy to set up: link or clone it in the task's space.

### When a task or a board moves

A task's folder follows it to another board, and a board's tasks' folders follow its new name.
A folder of the new board's name already there takes them one by one.

- `This task's folder stayed on {from}: board {to} has a folder of its name already. Move one of them away, then open the task.`
  status bar, at its right after `fix-auth moved to web`, coral; or in the task's space.
  > This task's folder stayed on core: board web has a folder of its name already. Move one of them away, then open the task.
- `This task's folder could not follow it to {to}: {}.`
  as above. The disk refused the move.
  > This task's folder could not follow it to web: oyez is not allowed to write there.
- `This task's folder moved to {to}, and what runs in it may not find it there: start it again.`
  as above. The way left at the old place could not be made.
  > This task's folder moved to web, and what runs in it may not find it there: start it again.
- `This task's {name} copy moved, and git could not follow it there.`
  as above, with `copy output`. Git did not take the copy's new place.
  > This task's api copy moved, and git could not follow it there.
- `The tasks' folders could not follow board {to}: {}.`
  status bar, at its right after `board core renamed engine`, coral.
  > The tasks' folders could not follow board engine: the disk is full.
- `The folder of {task} stayed under {from}: board {to} has one of its name already. Move one of them away, then open the task.`
  as above.
  > The folder of fix-auth stayed under core: board engine has one of its name already. Move one of them away, then open the task.

### The disk's reasons

What follows a colon when the disk said no, said plainly; anything else is the system's words.

- `the disk is full`
  after a message's colon.
- `oyez is not allowed to write there`
  after a message's colon.
- `the disk is read-only`
  after a message's colon.
- `no schema version`
  after a message's colon, when one of this Mac's own files (in oyez's folder or `.oyez/`) is
  not one oyez wrote.

## Sync and git

The vault commits what changed and syncs with its remote by itself. What oyez fixes or waits out
says nothing: a remote that moved as the vault pushed (pushed at the next sync), a lock another
git holds (tried again with the next change), a lock a crashed git left more than 10 minutes ago
(taken away, as git says to), a vault made by hand without git (its owner's choice). Offline,
pulled and a clash kept yours are states, in grey (`oyez-sync-states`), not messages.

- `The vault is not synced: its remote did not let this Mac in. Check that git reaches it (git pull in the vault).`
  status bar, at its right, coral, with `copy output` (what git printed). git's words name a
  refusal: permission denied, authentication failed, a 403.
- `The vault is not synced: its remote is not there. Check its address (git remote -v in the vault).`
  as above. git's words say the repository is not found.
- `The vault is not synced. oyez tries again in a few minutes.`
  as above, for whatever else git said when it fetched or merged.
- `The vault's changes are not pushed: git would not push them. oyez tries again in a few minutes.`
  as above, for a push refused (a hook, a protected branch).
- `The vault is not synced: it is on no branch. Switch it back to its branch, and oyez syncs it.`
  status bar, at its right, coral. Someone checked out a commit in the vault by hand.
- `{file} changed here and on the remote in a way git cannot merge, so the vault is not synced. Merge it by hand (git pull in the vault).`
  status bar, at its right, coral. A clash oyez cannot settle by keeping yours (a file git
  cannot merge at all); the vault is left as it was.
  > board.yml changed here and on the remote in a way git cannot merge, so the vault is not synced. Merge it by hand (git pull in the vault).
- `The vault was left in the middle of a merge oyez could not undo. Undo it by hand (git merge --abort, in the vault).`
  status bar, at its right, coral, with `copy output`.
- `The vault is not synced: its remote has {folder}/ in git, which holds each Mac's own settings, so nothing of it is taken. Remove it there (git rm -r {folder}, then commit and push).`
  status bar, at its right, coral. A teammate's push carried oyez's state; pulling it would
  write over the hooks you trusted.
  > The vault is not synced: its remote has .oyez/ in git, which holds each Mac's own settings, so nothing of it is taken. Remove it there (git rm -r .oyez, then commit and push).
- `The vault is not synced: it has {folder}/ in git, which holds each Mac's own settings. Remove it (git rm -r {folder}, then commit, in the vault).`
  as above, when the vault's own branch holds it.
  > The vault is not synced: it has .oyez/ in git, which holds each Mac's own settings. Remove it (git rm -r .oyez, then commit, in the vault).
- `{remote} has {folder}/ in git, which holds each Mac's own settings, so it is not cloned. Remove it there (git rm -r {folder}, then commit and push).`
  sheet (add vault), after cloning a team's vault.
  > github.com/acme/vault has .oyez/ in git, which holds each Mac's own settings, so it is not cloned. Remove it there (git rm -r .oyez, then commit and push).
- `The vault's changes are not committed: git does not know your name. Set it (git config --global user.name, then user.email), and oyez commits them.`
  status bar, coral, with `copy output`.
- `The vault's changes are not committed. oyez tries again with the next change.`
  status bar, coral, with `copy output`: anything else git said (a hook of the vault's, the disk).

### A task's code

What a task's copies changed shows on its card, in its space's status bar and in its diff pane.
Following them, keeping what a task brought and finding what done tasks brought are done again
by oyez (each launch, each read), so a miss says nothing; a file that cannot be read shows as not
shown, and one gone as git listed it is not there.

- `The changes in this task's {copy} copy could not be read.`
  pane (the diff pane), coral, with `copy output`.
  > The changes in this task's api copy could not be read.
- `This task works in no repo, so there is no code to compare.`
  pane (the diff pane), grey: a task of writing or research.
- `Its commits are gone from git: it changed {counts}.`
  pane (the diff pane), grey. A squash merge or a deleted branch let them go; what is left is
  what it was counted.
  > Its commits are gone from git: it changed +184 −22.
- `This file could not be marked as viewed.`
  pane (the diff pane), coral, with `copy output`.
- `No agent works in this space to take it: start one in a pane, then send it again.`
  pane (the diff pane), coral, under a note to an agent (⌘L), kept.
- `Its repo has no default branch to compare with: no origin/HEAD, main or master.`
  behind `copy output`, after the diff pane's `could not be read`.

### What git printed, in oyez's words

What a git oyez ran says when it says nothing itself, or never answers: behind `copy output`.

- `oyez could not run git ({}). Install Apple's command line tools (xcode-select --install), then try again.`
  behind `copy output`, or after a message in `oyez`.
  > oyez could not run git (No such file or directory). Install Apple's command line tools (xcode-select --install), then try again.
- `git {} ended with {exit}, and said nothing.`
  behind `copy output`.
  > git status --porcelain ended with exit 128, and said nothing.
- `git {} took longer than {} s and was stopped.`
  behind `copy output`; a fetch or a push stopped so is offline.
  > git fetch --quiet origin took longer than 30 s and was stopped.
- `git cat-file took longer than {} s and was stopped.`
  behind `copy output`.
- `git cat-file answered short.`
  behind `copy output`.
- `` git counted `{commits}` commits. ``
  behind `copy output`.
- `` git counted `{behind}` commits. ``
  behind `copy output`.

## Hooks and setup

A column's hooks run as a task lands in it; a failure stops the move and says so at the status
bar's left, as `oyez-check-failed` draws it, with `retry` and `move anyway`, its output in a tab
beside the agent. A task's copies are set up by `oyez setup` in its first pane. What oyez handles
says nothing: hooks you trusted that cannot be read are nothing trusted (each asked about, and
the next trust starts the list fresh), and what a copy lacks that cannot be listed is none.

- `Not moved to {to}:`
  status bar, at its left, after a coral dot: the move a hook stopped, its task taken back.
  > Not moved to done:
- `In {to}:`
  as above, the task left where it went (moved on since, or nowhere to go back to).
  > In done:
- `{title} failed`
  status bar, coral, after the heading; also what an agent's next turn hears.
  > cargo test failed
- `{how} in {repo}`
  as above, among several repos.
  > cargo test failed in api
- `{title} was stopped after {} minutes`
  as above: the hook ran past its time.
  > cargo test was stopped after 10 minutes
- `{title} could not start: {why}`
  as above.
  > cargo test could not start: the api folder it runs in is not there
- `back in {back} · {after}`
  status bar, grey, after the failure.
  > back in review · nothing else ran
- `nothing else ran`
  as above.
- `nothing after it ran`
  as above, hooks before it having passed.
- `the {} folder it runs in is not there`
  after `could not start:`.
  > the api folder it runs in is not there
- `{} would not start: {}`
  after `could not start:`: your login shell would not start.
  > zsh would not start: oyez is not allowed to write there
- `this Mac has no shell to run hooks in`
  after `could not start:`.
- `it ran nowhere`
  after `could not start:`.
- `its run stopped short: oyez has a bug`
  after `could not start:`: the thread running it ended without a word.
- `Your default hooks did not run: oyez's hooks.yml cannot be read. Fix it, and they run on the next move.`
  status bar, coral, with `copy output` (where in the file); `oyez task move`, then where. The
  board's own hooks ran.
- `{} cannot be read: {}`
  behind `copy output`, after the message above.
  > hooks.yml cannot be read: oyez is not allowed to write there
- `{} {e}`
  behind `copy output`, after the message above: where in the file, and what.
  > hooks.yml line 3: `hooks` holds keys like `on_status`
- `This hook is trusted for this move only: it could not be kept ({why}).`
  status bar, coral, after you chose to trust a hook.
  > This hook is trusted for this move only: it could not be kept (oyez is not allowed to write there).

### What an agent hears of a move it made

In an MCP tool's answer and `oyez task move`'s output (decisions.md §10).

- `no hooks run for {column}`
  > no hooks run for review
- `{column}'s hooks run now, in order: {all}`
  > review's hooks run now, in order: cargo test, cargo clippy
- `{column}'s hooks run once the person confirms them in oyez, in order: {all}`
  > done's hooks run once the person confirms them in oyez, in order: push, open the PR
- `{column}'s hooks run in order: {all}; {one} waits for the person to confirm it in oyez`
  > done's hooks run in order: cargo test, push; push waits for the person to confirm it in oyez
- `{column}'s hooks run in order: {all}; {} and {last} wait for the person to confirm them in oyez`
  > done's hooks run in order: test, push, open the PR; push and open the PR wait for the person to confirm them in oyez
- `{when}; if one fails, the task goes back to {from}. How they end reaches your next turn.`
  > review's hooks run now, in order: cargo test; if one fails, the task goes back to doing. How they end reaches your next turn.
- `{when}. How they end reaches your next turn.`
  > review's hooks run now, in order: cargo test. How they end reaches your next turn.

### `oyez setup` and `oyez link`

In the task's pane, each line oyez writes after a violet bar (`oyez-setup`).

- `could not start: {why}`
  `oyez setup`, coral, under a command.
  > could not start: zsh would not start: oyez is not allowed to write there
- `this Mac has no shell to run it in`
  after `could not start:`.
- `{shell} would not start: {}`
  after `could not start:`.
  > /bin/zsh would not start: oyez is not allowed to write there
- `not kept as trusted ({e}): it is asked about next time`
  `oyez setup` and `oyez link`, coral, after you answered `a` (always).
  > not kept as trusted (the disk is full): it is asked about next time
- `oyez could not write to this terminal: {}.`
  `oyez`, on stderr: its terminal closed, or a pipe broke.
  > oyez could not write to this terminal: Broken pipe.
- `The folder this terminal is in is gone: cd into the copy again, then run it there.`
  `oyez link`, on stderr.
- `This task has no copy of a repo, so there is nothing to link into.`
  `oyez link`, on stderr.
- `This task has several copies: run it in the one it is for ({}).`
  `oyez link`, on stderr, outside the copies.
  > This task has several copies: run it in the one it is for (api, web).
- `{file} is not inside the repo: name a file in it, like .env or config/keys.json.`
  `oyez link`, on stderr.
  > ../secrets.env is not inside the repo: name a file in it, like .env or config/keys.json.
- `Your checkout has no {file} ({}): name a file that is there.`
  `oyez link`, on stderr.
  > Your checkout has no .env (~/code/api): name a file that is there.
- `{file} line {line}: {why}`
  `oyez setup`, after its commands: what of `repos.yml` it could not use, as `oyez check` says it.
  > repos.yml line 3: a key that names no repo
- `{reference}: {e}`
  `oyez setup`, on stderr: the task it was named cannot be found.
  > fix-auth: no task has this id
- `The vault could not be read: {e}.`
  `oyez setup`, on stderr.
  > The vault could not be read: oyez is not allowed to write there.

### Reasons, after a colon

- `it is garbled ({e})`
  after a message's colon, when one of oyez's own files is not JSON.
  > it is garbled (offset 2: expected a key)
- `a newer oyez wrote it: update this one`
  after a message's colon, when one of oyez's own files was written by a newer oyez.

## Agents and connect

Connecting an agent adds oyez's hooks and tools to its own config, backed up and undone exactly
(Settings › Agents). What oyez handles says nothing: a backup of its own that is garbled is
none (a disconnect then takes out only what is oyez's), and agents connected to an oyez that
moved are brought up to date at launch.

### Settings › Agents, and at launch

- `Your agents still report to Atelier: they could not be moved over.`
  status bar, coral, with `open Settings` and `copy output`, at launch.
- `Your agents may not report to oyez: they could not be brought up to date.`
  as above: oyez moved, and the agents' hooks still name the old one.
- `Your agents still report to Atelier: this oyez has no command line beside it to move them to. Install oyez again.`
  status bar, coral, with `open Settings`, at launch.
- `This oyez has no command line beside it ({oyez}), so connected agents would report to nothing. Install oyez again, then connect.`
  Settings › Agents, coral, above the agents.
  > This oyez has no command line beside it (/Applications/oyez.app/Contents/MacOS/oyez), so connected agents would report to nothing. Install oyez again, then connect.
- `Codex asks once to trust these hooks, the next time it starts.`
  Settings › Agents, grey, under Codex's details.
- `oyez could not read {}: {why}. Fix that, then connect again.`
  Settings › Agents, coral, under the profile; `oyez welcome`, after `×`.
  > oyez could not read ~/.claude/settings.json: it is not JSON (offset 812: expected a value). Fix that, then connect again.
- `oyez could not add itself to {}: {why}. Fix that, then connect again.`
  as above.
  > oyez could not add itself to ~/.claude/settings.json: its `hooks` is not a JSON object. Fix that, then connect again.
- `oyez could not take itself out of {}: {why}. Fix that, then disconnect again.`
  as above, on disconnect.
  > oyez could not take itself out of ~/.pi/agent/mcp.json: its `mcpServers` is not a JSON object. Fix that, then disconnect again.
- `{} kept changing as oyez wrote to it, so oyez did not change it. Try again.`
  as above: the agent rewrote its config each time oyez read it.
  > ~/.claude/settings.json kept changing as oyez wrote to it, so oyez did not change it. Try again.
- `` Claude Code did not take oyez's tools: `{said}` said no. Try again. ``
  as above, with `copy output` (what `claude` printed).
  > Claude Code did not take oyez's tools: `claude mcp` said no. Try again.
- `` Claude Code did not answer `{said}` within {} s. Try again. ``
  > Claude Code did not answer `claude mcp` within 30 s. Try again.
- `Claude Code would not start ({}). Try again.`
  > Claude Code would not start (oyez is not allowed to write there). Try again.
- `Claude Code was not found where your shell looks, so it cannot be given oyez's tools. Connect again once it is.`
  as above, on connect.
- `` Claude Code was not found where your shell looks, so its `{}` server stays in {}. Disconnect again once it is. ``
  as above, on disconnect.
  > Claude Code was not found where your shell looks, so its `oyez` server stays in ~/.claude.json. Disconnect again once it is.
- `Atelier's {} could not be taken out of {folder}: {}. Remove it by hand.`
  as above.
  > Atelier's atelier.ts could not be taken out of ~/.pi/agent/extensions: oyez is not allowed to write there. Remove it by hand.
- `{failed} And oyez's backup of it, {}, could not be put back: {e}.`
  as above, after the sentence it follows.
- `{} could not be read: {}.`
  as above, and after a message's colon.
  > ~/.codex/config.toml could not be read: oyez is not allowed to write there.
- `{} could not be made: {}.`
  > ~/.pi/agent/extensions could not be made: the disk is full.
- `{} could not be written: {}.`
  > ~/.claude/settings.json could not be written: oyez is not allowed to write there.
- `{} could not be removed: {}.`
  > ~/.pi/agent/extensions/oyez.ts could not be removed: oyez is not allowed to write there.
- `oyez's backup {} could not be read: {}.`
  > oyez's backup ~/Library/Application Support/oyez/backups/claude.json could not be read: oyez is not allowed to write there.

What follows `could not read` or `could not add itself to`:

- `it is not JSON ({e})`
- `it is not a JSON object`
- `` its `permissions` is not a JSON object ``
- `` its `permissions.allow` is not a JSON list ``
- `` its `hooks` is not a JSON object ``
- `` its `hooks.{event}` is not a JSON list ``
  > its `hooks.Stop` is not a JSON list
- `` its `mcpServers` is not a JSON object ``
- `` it holds another server named `oyez`, which oyez never changes ``

### What an agent hears when it is refused

An MCP tool's answer, or `oyez` in a pane, read by the agent and often relayed to you. Each says
what to do, often which tool to call.

- `refused: not from one of oyez's panes or hooks, so nothing was run or typed`
- `refused: oyez cannot tell this agent is in one of its panes. If it is, reconnect it in Settings › Agents, then start it again`
- `the live tools work from an oyez pane: run the agent in a task's pane`
- `oyez is not running, and this tool needs it open: open oyez, then call it again`
- `oyez did not answer in time: try again`
- `oyez answered in a way this oyez does not know: update oyez`
- `oyez is busy with other requests: try again in a moment`
- `oyez did not answer in time: its window is busy. Try again in a moment.`
- `oyez has no vault open`
- `oyez shows no window on that vault: show it in oyez, then ask again`
- `the vault at {} is not open in this oyez`
  > the vault at ~/team-vault is not open in this oyez
- `this oyez names no vault, and several are open: update oyez`
- `` there is no task `{task}` in this vault ``
  > there is no task `fix-auth` in this vault
- `` the space of `{task}` is not open in oyez: call open_space first ``
  > the space of `fix-auth` is not open in oyez: call open_space first
- `` the space of `{task}` is not open in oyez, so no agent is there: open it with ⌘P (or open_space), start an agent in it, then send it again ``
- `` the space of `{task}` is open already: start its agent there ``
- `{task} has no shell pane to start {agent} in`
  > fix-auth has no shell pane to start Claude Code in
- `task {task} was deleted`
- `there is no pane {} in this space`
  > there is no pane 4 in this space
- `no pane {} of {task} is open in this oyez`
  > no pane 2 of fix-auth is open in this oyez
- `no agent works in the space{task}: start one in a pane, then ask again`
  > no agent works in the space of `fix-auth`: start one in a pane, then ask again
- `there is no file at {}`
  > there is no file at docs/plan.md
- `pane {} is running something: wait for it, or run in a new pane`
- `{} runs are going in this space: wait for one to end, or close one`
  > 4 runs are going in this space: wait for one to end, or close one
- `nothing was run in pane {} with run`
- `there is no other terminal in this space: open_pane opens one, run runs a command in it`
- `no place for a pane beside pane {}`
- `pane {} is your own: an agent never closes its own pane`
- `pane {} is the last in its space: it stays`
- `pane {} has changes the person has not saved: it stays`
- `only an agent in a pane of {task} writes as one`
- `the command is empty`
- `a run is one line: join commands with && or ;`
- `a run is typed as is: no control characters (U+{:04X})`
  > a run is typed as is: no control characters (U+001B)
- `` `{name}` is off: {} ``
  > `open_pane` is off: the person turned panes off for agents in Settings › Agents
- `` no tool `{name}` ``
- `` oyez does not do `{other}` ``
- `not JSON: {e}`
- `created, and not started: oyez could not read the new task's id`
- `created, and not started: {why}`
- `arguments are an object`
- `` `{key}`: {} takes nothing ``
- `` `{key}` is not something {} takes: {} ``
  > `colour` is not something create_task takes: board, title, spec, status, repos
- `` `{key}` is a string ``
- `` `{key}` is required ``
- `` `command` is required ``
- `` `path` is required ``
- `` `pane` is required ``
- `` `{key}` is true or false ``
- `` `{key}` is a whole number ``
- `` `{key}` is a string or a list of strings ``
- `` `columns` is a list of strings ``
- `` `repos` is a list of strings ``
- `` `fields` is an object of fields to set ``
- `` name the `task`: outside an oyez pane there is none of its own ``
- `nothing to update: give a status, title, fields or board`
- `wait {most} seconds at most, then call wait_for_exit again: your turn comes back to you meanwhile`
- `read {MAX_READ_LINES} lines at most at once`
- `` `direction` is right or down, not `{other}` ``
- `` `{task}`: {e} ``
  > `fix auth!`: a task id is letters, digits and - _
- `` `{new}`: {e} ``
- `` `{here}`: {e} ``

What the app says when a request is not one it reads (an `oyez` of another version, a tool not
oyez's):

- `not a request oyez understands: {e}`
- `not a request oyez understands: {why}`
- `this oyez speaks version {VERSION} of its protocol, not {version}: update oyez`
- `` this oyez does not know `{kind}`: update oyez ``
- `` `{word}` is not a state: working, waiting or done ``
- `nothing was asked`
- `a request is at most {} KiB`
- `the request could not be read: {e}`
- `not a request of agents' states`
- `not a request of a task's space`
- `oyez's answer could not be read ({why}): update this oyez, or the app`
- `oyez could not be reached ({e}).`
- `oyez hung up without answering: try again.`
- `oyez's answer was too long to read.`

What follows a colon there:

- `no version`
- `no {key}`
- `no kind`
- `no seconds`
- `no lines`
- `no pane`
- `no pid`
- `no text`
- `its code`
- `no answer in it`
- `an answer of a kind it does not know`
- `not UTF-8`

## The command line

`oyez` on stderr, after `oyez:` (or `oyez status:`, `oyez mcp:`); its usage errors after them
say `(see oyez help)`.

- `` `{flag}` needs a value ``
- `` `--starting` is claude, pi or codex, not `{name}` ``
- `` `link` needs a file from your checkout, like `oyez link .env` ``
- `` `open` needs a file, like `oyez open docs/plan.md` ``
- `` --line is a line number, not `{value}` ``
- `` `send` needs what to send, like `oyez send /quality-check` ``
- `` `board` needs a subcommand: board list, board new <name> ``
- `` `board new` needs a name ``
- `` `task` needs a subcommand: list, new, show, path, section, move, edit ``
- `` `task new` needs a title ``
- `` `task new` needs --board <board> ``
- `` `task section` needs a name: task section Implementation ``
- `` `task move` takes one status ``
- `` `task move` needs a status, a board or both: task move <task> <status> [--board <b>] ``
- `` `--set` takes key=value ``
- `nothing to edit: use --title or --set key=value`
- `` unknown command `{} {sub}` ``
  > unknown command `task delete`
- `` unknown command `{word}` ``
- `` `{}` is not something this command takes ``
  > `--force` is not something this command takes
- `` `{flag}` is not an option of `{command}` ``
- `Run it in a task's pane, or in a copy on its branch (task/<id>).`
  `oyez setup` and `oyez link`, outside a task.
- `Run it in a task's pane: its agent is started on its task.`
  `oyez welcome`, outside a task.
- `oyez open shows a file in a task's space: run it in a task's pane in oyez.`
- `oyez send types into a task's agent: run it in a task's pane or hook in oyez, or name the task, TASK_ID=<id> oyez send ...`
- `oyez is not running: open it, then run this again.`
  `oyez open` and `oyez send`.
- `There is no file at {}.`
  `oyez open`.
  > There is no file at docs/plan.md.
- `The folder this terminal is in is gone: cd into a folder that is there, then run it again.`
  `oyez open`.
- `This Mac gives no home folder: connect your agent in Settings › Agents.`
  `oyez welcome`.
- `oyez could not tell where it is ({e}): connect your agent in Settings › Agents.`
  `oyez welcome`.
- `welcome asks in a terminal: run it in one, or connect your agent in Settings › Agents.`
  `oyez welcome`, run where nothing can answer it.
- `your username could not be kept: {e}`
  `oyez welcome`, coral, after `×`.
  > your username could not be kept: the disk is full
- `the brief is not shown beside: {why}`
  `oyez welcome`, grey, as its agent starts.
- `Its program is not where it was found: look for agents again in Settings › Agents.`
  `oyez welcome`.
- `{} would not start: {}.`
  `oyez welcome`: the agent chosen.
  > /opt/homebrew/bin/claude would not start: oyez is not allowed to write there.
- `oyez could not update: {why}`
  `oyez install-release`, on stderr: a release's review only.
- `say working, waiting or done`
  `oyez status`, on stderr; an agent's hook, which never fails.
- `` say working, waiting or done, not `{word}` ``
- `{flag} takes a number, not {value}`
  > --exit takes a number, not nothing
- `` `{other}` is not one of --harness, --session, --resume, --message, --command, --cwd, --ended, --exit, --duration-ms, --turn ``
- `` TASK_ID `{task}` and OYEZ_PANE `{pane}` do not name a pane ``

## Vaults

- `The {} folder holds other files, and a vault needs a folder of its own: choose an empty one.`
  sheet (first run, add vault), or status bar, coral, after Open folder.
  > The Documents folder holds other files, and a vault needs a folder of its own: choose an empty one.
- `The vault is made, but git could not start its history.`
  sheet (first run, add vault), coral, with what git printed.
- `The vault is there, but oyez's settings could not be saved ({e}): add it again at the next launch.`
  status bar, coral, after Open folder.
- `The {name} vault could not be read: {}. It shows nothing until it can be.`
  status bar, coral, at launch.
  > The work vault could not be read: oyez is not allowed to write there. It shows nothing until it can be.
- `This vault comes back at the next launch: oyez's settings could not be saved ({e}).`
  status bar, coral, after Remove from oyez.
- `The vault's new name is not kept for the next launch: oyez's settings could not be saved ({e}).`
  status bar, coral, after a rename in the switcher.
- `The vaults are back in their order: oyez's settings could not be saved ({e}).`
  status bar, coral, after a vault was dragged in the switcher.
- `Finder could not show the {name} folder: it is not where it was.`
  status bar, coral, after Show in Finder.
  > Finder could not show the team-vault folder: it is not where it was.
- `Finder could not show the {name} folder ({e}).`

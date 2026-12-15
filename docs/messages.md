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

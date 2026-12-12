# An agent sets up a new vault

Status: built (12 December 2026), as below; the drawings kept by David ("I like it"). Task
`oyez/agent-onboarding`. Mockups: `oyez-first-run`, `oyez-set-up-connect`, `oyez-set-up-working`.
The brief as shipped is `crates/core/src/first_task/brief.md`; the draft below is how it began.

oyez fits how someone works through four plain files (`board.yml`, `repos.yml`, `template.md`,
the boards themselves), and today a new user writes them by hand, reading `decisions.md` to know
how. Their agent writes YAML well, can read their repos, and can try a setup command before it is
written down. So the first run can hand the fiddly part to it, as a task.

## The rule, in one sentence

**Your first task can be setting oyez up: your agent reads its brief, asks how you work, writes
the vault's files, and you read what it wrote before you move it on.**

Not a wizard: the loop itself, on day one. An agent working in a pane, its dot lime then blue,
the task in review with its summary, your call.

## What the person sees

1. **The first run offers it** (`oyez-first-run`, the draft row). Start fresh's row becomes
   **Set up with an agent ⌘↵**, its solid button, and **Create empty**, a link; one quiet
   sentence says what the first does. Both make the vault as Create does today (`boards/tasks`,
   `git init`); the first also writes `boards/tasks/set-up-oyez.md` from the brief and opens its
   space, the task file (in its preview) beside a shell. Join a team is unchanged.
   *The call drawn:* the agent's way is the main action, as the audience already runs an agent
   every day. The other reading, Create kept as the button and the agent's way a link beside it,
   is one line to change.
2. **Connecting comes first, in the app** (`oyez-set-up-connect`). Until an agent is connected,
   the status bar's left says `connect an agent first · connect` in this space (where every other
   screen says `no agents connected · connect`), `connect` opening Settings › Agents, which
   already merges, backs up and undoes exactly. Not in the shell's header: a pane's header says
   nothing of it (§6 Board, David, 6 December 2026). The brief's first lines say the same to
   whoever reads it.
3. **The agent at work** (`oyez-set-up-working`). You type `claude`, `codex` or `pi` and say
   `go`: connected, it has oyez's tools, and `get_task` with no task is its pane's own, the brief.
   It asks its questions in its pane (blue while it waits on you), tries each setup command in a
   pane of its own (`run`, `npm ci · 41s`), writes the files, and moves the task to review.
4. **Your call.** The task in review, its `## Implementation` a line per file written, each path
   a link in the preview (⌘-click or a click opens it beside). Moved to done, it goes quiet. Sent
   back with a word in the agent's pane, it changes what you asked.

## The brief

Shipped with the app, versioned with it, written as a task file (`set-up-oyez.md`). It is the
whole of what the agent is told: oyez types nothing into it (§3). Read without an agent, it is the
checklist. Draft (since 12 December 2026 it speaks to the agent alone: David, the person chose it in the welcome):

````markdown
---
status: todo
created: 2026-12-12
---

# Set up oyez

## Spec
Fit this vault to your repos and the way you work. Your agent asks you a few questions, writes
the vault's files, tries each setup command, and moves this task to review with what it wrote.
You read it, and move it on. Rather do it by hand? This is the checklist.

**To start:** connect your agent in Settings › Agents (⌘,), then type `claude`, `codex` or `pi`
in the pane beside this one and say `go`.

### oyez in five lines
- A board is a folder in `boards/`; a task is a markdown file in it, in the column its `status:` names.
- Opening a task makes a copy of each of its repos on `task/<id>` and opens its space, terminal panes in that copy.
- An agent works in a pane where the person sees it; its dot says working, or waiting on them.
- The agent keeps its task's status true; the person decides when the work is done.
- Three files, all optional, fit oyez to how someone works: below.

### Ask, one question at a time
Read what answers itself first (each repo's README, its package files, its CI); ask the rest.
1. Which repos the work happens in, and where each is checked out on this Mac.
2. How finished work lands: a pull request, a merge into main, or neither.
3. What must pass before it does: tests, a lint, a build.
4. Whether work stops in review for the person to read before it lands.
5. Which boards: one per project or side of their life, or one for everything.

### Write, in this vault only ($OYEZ_VAULT)
**Boards:** `oyez board new <name> --columns todo,ongoing,review,done`. `tasks` is there already,
holding this task.

**`board.yml`**, in each board's folder: its columns, and the hooks that run when a task lands in
one, in its copy of each repo, in order. The first that fails stops the rest and takes the task
back where it came from.

```yaml
columns: [todo, ongoing, review, done]
hooks:
  on_status:
    review:
      - name: check
        cmd: cargo test
    done:
      - name: push
        cmd: git push -u origin HEAD
      - name: open a pull request
        cmd: gh pr create --fill
```

Never run a hook to try it: oyez asks the person before each one first runs.

**`repos.yml`**, at the vault's root: how a task's copy of each repo gets ready before its shell
starts. `$MAIN_CHECKOUT` is the person's own checkout of the repo.

```yaml
github.com/acme/api:
  setup:
    - ln -sf "$MAIN_CHECKOUT/.env" .env
    - npm ci
```

Try each command before writing it: clone the repo into the vault's `.oyez/scratch/<name>` with
`git clone --local <checkout>`, run the command there with `run`, `MAIN_CHECKOUT` set to the
checkout, and keep only what passes. Delete the scratch clone after.

**`template.md`**, beside `boards/`, only if their tasks should hold more than a spec, the agent's
summary and open questions. `{title}` and `{spec}` are filled in.

### Never, without a yes in this pane
- Change anything outside this vault: their repos, their CLAUDE.md or AGENTS.md, their config.
  oyez connects agents itself, in Settings › Agents.
- Push, or add a remote.
- Make tasks of their work. Existing issues (GitHub, Linear, a TODO.md) become tasks if they ask.

### Finish
Move this task to review. In `## Implementation`, a line per file written, its path first, then
what it does; then what you could not try.

## Implementation
<!-- the agent moves the task as its work goes, without asking: to ongoing when it starts the work, to review with its summary of the work here (rewritten each time), to done when the person says it is merged, or straight to done with its summary when there is nothing to merge -->

## Open questions
````

## The welcome in the first task's shell (built)

David, 12 December 2026, after trying it: "I'd run something in the terminal like oyez setup with
the oyez banner and asking what agent they want to set up", then his calls: the banner there,
yes; detect the harnesses, connect those you pick, several at once; ask which to run, showing the
prompt it gets; launch it on that prompt. Drawn: `oyez-set-up-welcome`.

- The first task opens on its shell alone, the task file closed (⇧⌘E shows it).
- `first_task::create` saves the shell pane with a first command, `welcome` (a saved pane's
  `first`: one word, an `oyez` command, never a line of its own); the space runs it with the
  `oyez` beside the app at the shell's first prompt, as a new task's runs `setup`, then saves
  itself without it, so it greets you once.
- `oyez welcome` (`core::welcome` decides, `oyez` asks): the banner (`core::banner`); your
  GitHub or GitLab username, pre-filled from ssh, the one place it is set (decisions.md §3); each
  profile as Settings › Agents lists it (`connect::offered`, moved from the app so the two never
  differ), its folder and version, connected ones ticked already, agents not found said, in a menu
  (↑ ↓, space ticks, ↵ connects, Esc skips; David: "a multiselect menu"), connected as Settings
  does (`Profile::link`); then which to start, a menu of one, the prompt shown as sent above it; the pane becomes the agent's (`exec`), in its own profile.
- An agent whose hooks run another `oyez` (the installed app's, seen from a build) counts as
  connected: it works, a pane saying which app to reach, and nothing of yours is rewritten
  unasked.
- **A decided rule moved** (§3, positioning §2, §3, §5, §11): oyez still never starts or prompts
  an agent of its own accord; at the welcome it starts the one you pick, on a prompt it shows you
  first.

## Calls (the task's open questions, with what is drawn)

- **Joining a team:** Start fresh only. A cloned vault has its files; what a new member needs
  (their clones, `oyez link .env`) is `repos.yml` and `oyez setup` already, on their first task.
- **Importing work:** out. One line in the brief says it can be asked for; the agent can do it
  with `create_task` when asked, with nothing built.
- **Which agent:** the same brief for all, no recommendation: `claude`, `codex` or `pi`, as
  §3 and positioning (Foundation B) say.

## Where it differs from the task's spec

- **No "diff of the vault", and Done commits nothing.** The task has no repo, so it has no diff
  pane, and a vault diff would be a git panel (§6). The vault commits itself as files change
  (§12: `boards/`, `repos.yml`), each version the agent wrote kept, so there is nothing for Done
  to commit. What you read is the summary, a line per file, each a link. **One gap:**
  `template.md` is not committed by the vault today (`autocommit::BOARDS`, `REPOS`), though it is
  shared with the vault (§3). Proposed: commit it too, its own small fix, test first.
- **`connect an agent first`** is in the status bar, not the space's panes (item 2 above).

## How it is built

Test first, one behaviour a cycle; the IO in thin wrappers.

1. **`core::first_task`**: `file(created)`, the brief (`include_str!` of
   `crates/core/src/first_task/brief.md`) with its date; `create(root, board, created)` makes the
   vault as Create does, the task (never over one there), its space (a shell, the brief in its
   preview beside it) and the window's place, its space.
2. **The brief is tested like code** (the task's constraint): it reads as a `Task` with its three
   sections; each fenced `yaml` block reads with nothing left out by the reader of the file the
   paragraph before names (`BoardConfig::from_raw`, `Repos::from_raw`: no `bad_hooks`, `bad`,
   `unknown_hooks`, its hooks and setup read); every `oyez` command it names parses (the cli's
   own test); every variable it names (`$OYEZ_VAULT`, `$MAIN_CHECKOUT`) is one a pane
   (`task_folder::env`) or a setup command (`setup::VARIABLES`) is given. A format that changes
   fails the test until the brief follows.
3. **The first run's row** (`first_run.rs`): the two actions, ⌘↵ the agent's; then the window
   opens on the task's space, saved by `create`.
4. **The status bar's words** in that space while no agent is connected (`window::no_agents`).
5. **`template.md` committed with the vault** (`autocommit::SHARED`, `vault::Refresh::Shared`).
6. `decisions.md` §6 First run, §20 (the two mockups) and `positioning.md` (a line in Foundation
   A: your agent can write these files for you) in the same commit as the call.

**Done when:** a new user on a clean Mac goes from the first run to a vault fitted to their repos
and workflow, written by their agent and read by them, without opening a YAML file unless they
want to.

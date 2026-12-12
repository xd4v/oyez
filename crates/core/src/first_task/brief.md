---
status: todo
created: {created}
---

# Set up oyez

## Spec
Fit this vault to your repos and the way you work. Your agent asks you a few questions, writes
the vault's files, tries each setup command, and moves this task to review with what it wrote.
You read it, and move it on. Rather do it by hand? This is the checklist.

**To start:** the shell beside this pane asks which of your agents to connect, then which to
start on this task, showing the prompt it starts with (`oyez welcome`). Or connect one in
Settings › Agents (⌘,), type `claude`, `codex` or `pi` there and say `go`.

### oyez in five lines
- A board is a folder in `boards/`; a task is a markdown file in it, in the column its `status:` names.
- Opening a task makes a copy of each of its repos on `task/<id>` and opens its space, terminal panes in that copy.
- An agent works in a pane where the person sees it; its dot says working, or waiting on them.
- The agent keeps its task's status true; the person decides when the work is done.
- Three files, all optional, fit oyez to how someone works: `board.yml`, `repos.yml` and `template.md`, below.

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
`git clone --local <checkout>`, run the command there (`cd` into it first, `MAIN_CHECKOUT` set
to the checkout; with `run` when oyez offers it, so the person sees it), and keep only what
passes. Delete the scratch clone after.
oyez finds a checkout directly in the home folder; one elsewhere it asks for the first time a task
names its repo: tell the person.

**`template.md`**, beside `boards/`, only if their tasks should hold more than a spec, the agent's
summary and open questions. `{title}` and `{spec}` are filled in.

### Never, without a yes in this pane
- Change anything outside this vault: their repos, their CLAUDE.md or AGENTS.md, their config.
  oyez connects agents itself, in Settings › Agents.
- Push, or add a remote.
- Make tasks of their work. Existing issues (GitHub, Linear, a TODO.md) become tasks if they ask.

### Finish
Run `oyez check` until it says every file reads as written: it names each mistake oyez would
make of them, with its file and line. Then move this task to review. In `## Implementation`, a
line per file written, its path first, then what it does; then what you could not try.

## Implementation
<!-- the agent moves the task as its work goes, without asking: to ongoing when it starts the work, to review with its summary of the work here (rewritten each time), to done when the person says it is merged, or straight to done with its summary when there is nothing to merge -->

## Open questions

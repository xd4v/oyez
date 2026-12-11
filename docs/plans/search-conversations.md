# Search finds what you and your agents said

Status: proposed (11 December 2026), waiting on David's call. No code yet.

⇧⌘F finds a task by what its terminals show (§6, `atelier-search`). For an agent's pane that is
the wrong source: what a TUI draws is not its conversation. This plan reads the conversation
where the harness keeps it, its own transcript, and finds it as task files are found.

One sentence: **search finds what you and your agents said in a task, even after the session
ended.**

## What search misses today (measured 11 December 2026)

- **pi draws on the alternate screen by default.** pi 1.8 defaults `tuiMode` to `fullscreen`
  (`TuiAltScreen`), so a pi pane's history is empty and search finds only the screenful it shows.
  Read from this task's own pi pane (`read_pane`, 1,000 lines asked): about 100 lines came back,
  the screen, and the opening message of the session was already gone after 15 tool calls.
- **What a TUI shows is not what was said.** Tool output is collapsed (`... (8 earlier lines,
  ctrl+o to expand)`), thinking is summarised, long lines are wrapped to the pane's width, and a
  phrase cut by the footer or a redraw is not found.
- **Inline TUIs clear the history and draw it again.** pi in `regular` mode clears with
  `ESC[2J ESC[H ESC[3J` (`pi-tui/dist/tui-main-screen.js:248`), which the emulator honours, then
  prints its whole render again, capped by the pane at 10,000 lines (`theme.rs:639`). Claude
  Code is said to clear and redraw on resize too (not measured here).
- **A session not running in a pane is found only by what its pane kept at quit**, and an
  agent's pane that comes back by resume holds what the agent draws again (for pi, one screen).

So making scrollback complete (the cheaper idea in the task) cannot work: for pi there is no
scrollback, and for any TUI the text drawn is the wrong text.

## The transcripts

| | Claude Code 2.1 | pi 1.8 |
|---|---|---|
| Where | `<profile>/projects/<cwd, / and . as ->/<session>.jsonl` | `<agent dir>/sessions/--<cwd, / as ->--/<time>_<session>.jsonl` |
| Documented | The path is (`transcript_path` in every hook payload); the lines are not | Yes, `docs/session-format.md`, versioned (`"version":3` in its header, older ones migrated) |
| You | `type:"user"`, `message.content` a string or `text` blocks; skip `isMeta`, `isCompactSummary`, `tool_result` blocks, `<system-reminder>` | `type:"message"`, `message.role:"user"`, `text` blocks |
| The agent | `type:"assistant"`, `text` blocks (not `thinking`, `tool_use`) | `role:"assistant"`, `text` blocks (not `thinking`, `toolCall`) |
| On this Mac | 980 files, 4.3 GB | 570 files, 2.2 GB |
| Under `vault/work` | 68 files, 163 MB (largest seen anywhere: 85 MB) | 41 files, 42 MB |
| What was said | 0.5% of the bytes: 0.8 MB | 1%: 0.4 MB |

Claude Code's line format is an internal detail, but its shape is the Messages API's (`role`,
`content` blocks) and has held across the versions on this Mac; a line we cannot read is skipped,
never an error. Codex (28 sessions here, `~/.codex/sessions/YYYY/MM/DD/rollout-*.jsonl`, also
role-tagged) waits until someone uses it in Atelier.

## The design

### 1. Read what was said (`core::conversation`, pure)

`said(harness, line: &str) -> Option<Said>`: who (`you` or the agent) and the text, from one
JSONL line, by our own `json.rs`. Tested with real lines from both harnesses, trimmed and
anonymised. Thinking, tool calls, tool output, attachments and injected context are not what was
said.

A line is parsed only when a substring check says it can hold what was said (Claude Code: an
`"type":"assistant"` line with a `"type":"text"` block, or a `"type":"user"` line without
`"tool_result"`; pi: a `"role"` of user or assistant with a `"type":"text"` block). Measured on
the transcripts under `vault/work`, this keeps exactly the lines that hold what was said and
misses none: Claude Code's 2,295 lines (3.6 MB of 163 MB), pi's 1,207 (3.6 MB of 42 MB). The
multi-megabyte lines (tool output, images in base64) are never parsed, and the longest line
parsed is 16 KB. `json.rs` builds a whole tree per line, so this check is what keeps it fast.

A transcript with turns in it but nothing read is a format we no longer understand, not an empty
conversation: search's footer says so (`Claude Code's conversations could not be read`), never
silently finding nothing.

### 2. Find a task's transcripts (`core`, thin IO)

A transcript belongs to a task when its `cwd` is in the task's folder (a worktree or the task
folder itself). This finds sessions from before this ships, sessions after a `/clear`, and
sessions in a pane since closed, with nothing recorded. Each profile's root comes from the
agents' settings (`CLAUDE_CONFIG_DIR`, `PI_CODING_AGENT_DIR`, as `in_profiles` already reads);
a folder is picked by its name and confirmed by the `cwd` its file says (the names are lossy:
`a-b/c` and `a/b-c` share one).

### 3. Keep what was said, not the files (app, off the UI thread)

Reading the 205 MB under `vault/work` takes about half a second (Python's C parser: 0.54 s for
Claude's 163 MB), and it grows every day. So the app keeps, in memory, each transcript's said
lines and how far it read: opening search reads only what was appended since (JSONL is append
only; a file that shrank is read again). The first open after launch reads all, off the UI
thread, its conversation results arriving after the task files'. Bounded: 64 MB of said text at
most (today 1.2 MB), the latest sessions first, as kept histories are; and at most 512 MB of
transcript read by one opening, the latest changed first, the rest read by the next (a year of
sessions must not make the first search after launch slow).

Resumed and forked sessions copy the conversation before them into a new file: under
`vault/work`, 392 of 1,034 things said are in two or more of their task's transcripts. A task
shows each thing said once, from its latest session.

No index on disk: the text a task's agents said is small enough to search as task files are
(20 full panes take 15 ms; this is a fraction of that).

### 4. Show and open (`core::search`, app)

A line found in a conversation shows under its task after its file's lines, said by who said it:
`you`, `Claude Code`, `pi`. The footer's sources read `titles · task files · conversations ·
terminals`.

Open: an agent pane's terminal lines are mostly the same words drawn again, so a task would show
each twice. Dropping an agent pane's terminal lines removes the double, but also what only its
screen holds (a test failure printed by a tool, which the transcript keeps as tool output, not as
said). Proposed: drop them, as what was said is what people search for; David's call.

↵ opens the task's space with the pane running that session focused (the session id the hooks
already report). A session no pane runs opens the space as it is.
Scrolling a running agent's TUI to the message is not possible from outside it, and the row
itself shows the words found.

### Privacy

Transcripts hold everything, pasted secrets included. They are read on this Mac only, held in
memory only while Atelier runs, and nothing of them is written anywhere.

## Left out, on purpose

- Every session on the Mac: a result must open somewhere, so only a task's.
- Tool output and thinking: not what anyone remembers saying.
- Resuming a past session from a result: a second feature; the space's own `+` does it.
- Codex, until it is used here.

## Build order (test first, one commit each)

1. `said` for Claude Code lines, then pi lines, each behind its substring check (core, pure).
2. A task's transcripts by its folder, confirmed by `cwd` (core, `tests/` with a temp profile).
3. The incremental reader, its two bounds, and a transcript read as unreadable (core).
4. Conversation lines in `search`, named by who said them, each said once a task (core).
5. The app: read on open, off the UI thread; ↵ focuses the session's pane; the footer says a
   harness it could not read.
6. The mockup's row and footer, then `decisions.md` §6.

About three days.

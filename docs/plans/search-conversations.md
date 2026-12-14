# Search finds what a terminal showed earlier

Status: waiting on `pane-word-names` (each pane's 4-letter id). David likes the direction (15
December 2026, mockup `oyez-search-earlier`); its row is drawn again with pane ids once they ship,
then built. No code yet.

One sentence: **search finds any line a terminal showed you, even after it left the screen.**

## What search misses today (measured 11 December 2026)

Search reads what a pane holds now: its screen and its history. A line is lost when a program
draws over it instead of scrolling it away:

- **pi draws on the alternate screen by default** (pi 1.8, `tuiMode: fullscreen`), so a pi pane
  has no history. Read from this task's own pi pane: 1,000 lines asked, about 100 came back, and
  the session's opening message was gone after 15 tool calls.
- **An agent's reply grows on the same rows**, token by token, and a spinner redraws its row many
  times a second.
- **Inline TUIs clear the history and draw it again.** pi in `regular` mode clears with
  `ESC[2J ESC[H ESC[3J` (`pi-tui/dist/tui-main-screen.js:248`), then prints its render again.

## Why not the agents' transcripts

The first draft of this plan read Claude Code's and pi's own session files. It works for those
two only, depends on a format Claude Code does not document, and finds what was said rather than
what you saw. Reading what the terminal showed works for every program (any agent, Codex, a
shell) and breaks with no release. What it gives up: tool output an agent collapsed stays
collapsed, and nothing from before it ships, or from outside oyez, is found.

## The design

### 1. The rule (`core`, pure)

**A line is kept when it is drawn over after showing for at least half a second, or when its pane
closes.**

- A spinner changes faster than that: never kept.
- A reply growing on its row is kept once, when it stops changing; a version kept earlier that
  the next one starts with is dropped.
- A redraw printing the same lines again adds nothing: a line already kept is not kept again.
- What scrolls into the history is the history's, as today.

`Seen` takes each batch's rows as text, with the time, and returns the lines to keep. Tested on
plain strings and given times, without a terminal.

### 2. Where it runs (`crates/terminal`)

On the reader thread, after each batch of output, never on the UI thread: each row on screen is
hashed and compared with its last hash; a changed row's text is copied out within the lease
`session.rs` already takes, and compared after it is let go, so a frame never waits on it. The
time a row changed is all the half second needs: no timer, no polling.

### 3. Kept, bounded

At most 2 MB of kept lines a pane, the oldest dropped first. Saved at quit with the pane's history
in `histories/` (§6 Space: this Mac only, readable only by you, never in the vault), so a closed
space is found by them too.

### 4. Search (`core::search`, app)

Kept lines are searched after a pane's screen and history, a line in both shown once. Each is
named by its pane, as a terminal line is (with pane ids: the id, then in grey what the pane is
for, `tamo pi`), and says when it showed, on the right (`2h ago`). The footer's sources stay
`titles · task files · terminals`.

↵ on a line no longer in its pane opens the task's space with that pane focused, nothing
selected: the row already showed the words, and its age says why they are not on screen.

## Performance

Not measured yet; estimated: hashing a 50 by 200 screen takes about 10 to 20 µs a batch, far less
than parsing the batch. The risk is the lock, kept short by copying out before comparing. Step 1
is a benchmark: six panes streaming as fast as they can, with and without the rule. More than 2%
on a batch's parse time, or a frame missing 16 ms, and it stops there.

## Left out, on purpose

- Showing a kept line inside its pane after ↵ (a second screen).
- A phrase across a line the program wrapped itself (search already joins lines the terminal
  wrapped); could come later as reading a line break as a space.

## Build order (test first, one commit each)

0. Wait for `pane-word-names`; draw `oyez-search-earlier` again with pane ids, for David.
1. The benchmark, on a stub of step 3's hook; stop if it fails its bound.
2. `Seen`, the rule (core, pure).
3. The reader thread's hook, its bound, kept with the history at quit (terminal).
4. Kept lines in `search`, said once, with when they showed (core).
5. The app: ↵ focuses the pane; then `decisions.md` §6 and the mockup's draft kept.

About two days after the wait.

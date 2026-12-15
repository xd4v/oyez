# Search finds what a terminal showed earlier

Status: built (16 December 2026): `3f10da2`, `d09f3fb`, `8f8ef25`, `9f8decc`, `0be8ac6`, as below.
Changed from the plan while building: the reader looks at most every 100 ms, not at every batch
(the first benchmark measured 50 us a look and +18% on six floods); the rule follows a line's text,
not its row, so a full-screen agent scrolling its view keeps its lines; and the performance bound
rests on what a look costs and how often it runs, since a loaded Mac swings the floods by 6%.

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

### 1. The rule (`core::earlier`, pure)

**A line is kept when it leaves the screen after showing for about half a second.**

- A spinner changes faster than that: never kept.
- A reply growing on its row is kept once, whole: a version kept just before that the next one
  starts with is dropped.
- A redraw printing the same lines again adds nothing: a line already kept is not kept again.
- A line that scrolls into the history leaves the screen too, and is kept; search finds it once,
  where it still shows. What the screen shows when its pane closes is its history's.

`Earlier` takes each look at the screen (each line's hash, the text of those it did not hold, the
time, and how long the screen was still before), and keeps what left. It follows a line's text,
not its row, so a full-screen agent scrolling its view keeps its lines. Tested on plain strings
and given times, without a terminal.

### 2. Where it runs (`crates/terminal`)

On the reader thread, never the UI's: just before a batch is parsed, at most every 100 ms, each
row on screen is hashed (`screen::Glance`) and only the rows `Earlier` does not hold are copied.
The emulator is free then (alacritty's reader holds the lease), so no frame waits on it. The
first batch after a pause is always looked before, so a still screen is seen before it is drawn
over: no timer, no polling.

### 3. Kept, bounded

At most 2 MB of kept lines a pane, the oldest dropped first. Saved at quit beside the pane's
history, `<pane>.earlier` in `histories/` (§6 Space: this Mac only, readable only by you, never in
the vault), an agent's pane's too; handed back when its space reopens, so a closed space is found
by them, and what is kept goes on.

### 4. Search (`core::search`, app)

Kept lines are searched after a pane's screen and history, a line in both shown once. Each is named
by its pane, as a terminal line is (its id, then what the pane is for, `tamo pi`), and says when it
showed, on the right (`2h ago`). The footer's sources stay `titles · task files · terminals`.

↵ on a line no longer in its pane opens the task's space with that pane focused, nothing
selected: the row already showed the words, and its age says why they are not on screen.

## Performance (measured, release, on a loaded Mac: `tests/budget.rs`)

- One look at a full 200 x 50 screen: 36 us, whether its rows are new or known. At most ten a
  second: under 0.5 ms of a pane's reader a second.
- An agent redrawing a 120 x 40 screen 3,000 times, a millisecond apart: no CPU you can measure.
- Six panes each streaming 20 MB: +1.8% (median of six, each way first as often), frames no
  slower; the same benchmark swings by 6% either way with the Mac's load, so it fails only on 10%.
- The existing budgets hold: a keystroke reaches the grid in 84 us (p99 6.2 ms of 8), output at
  111% of macOS's PTY ceiling.

The look is taken just before a batch is parsed, while alacritty's reader holds the lease and the
emulator is free: no frame ever waits on it; were the emulator ever locked, one look is skipped.

## Left out, on purpose

- Showing a kept line inside its pane after ↵ (a second screen).
- A phrase across a line the program wrapped itself (search already joins lines the terminal
  wrapped); could come later as reading a line break as a space.

## Built (one commit each, test first)

1. The reader's look before each batch, and the benchmark: `3f10da2`.
2. The rule, `core::earlier`: `d09f3fb`.
3. The reader feeds the rule; what a pane kept survives quitting, an agent's pane's too:
   `8f8ef25`, `9f8decc`.
4. Search finds kept lines with when they showed; ↵ opens the pane: `0be8ac6`.
5. `decisions.md` §6 and §20, `positioning.md`, the mockup's draft kept.

# Agents that keep working after ⌘Q: plan

- **Status:** built (David, 13 December 2026: "go implement this"; tried in a debug app the same day), on `agents-outlive-quit`. C is off by default (David); D is not planned (David: no).
- **Spec:** `mockups/oyez-quit.html`, `mockups/oyez-menu-bar.html`, and the task's file
  (`boards/oyez/agents-outlive-quit.md`), whose investigation this plan settles.
- **Changes:** decisions.md §6 ("Quitting oyez ends every pane's process", "never all at launch"),
  §7 (the menu bar), §18 item 18; positioning.md §4 (pillar 1, the menu bar), in the commits that
  build each.

## The calls (David, 13 December 2026)

| | What | Call |
| --- | --- | --- |
| A | ⌘Q with agents working or hooks running asks first, naming them | yes |
| B | **Keep them working**: the window closes, oyez leaves the Dock and stays in the menu bar | yes |
| C | Settings › Agents › bring agents back at launch | yes, off by default |
| D | a helper process that owns the terminals, so agents outlive a crash or an update | later |

The drawings' three open calls, taken with "this is great": the window's close button keeps them
working too (a closed window always means oyez is in the menu bar); the item shows only while the
window is closed; a lime dot on a light menu bar gets a dark half-pixel ring. From the notes on the
drawings: the dots breathe in the item and in its menu, and hooks running count, in violet.

## A. ⌘Q asks while anything works

- **When:** an agent works (lime) or a hook runs (violet), in any vault open. Otherwise ⌘Q quits at
  once, as today. Waiting agents alone never ask: quitting loses them nothing, they come back
  waiting.
- **The sheet** (`oyez-quit`): `Quit oyez?`; a sentence; a row per agent working (its harness, its
  task, what it does: `Claude Code  drag-cards · thinking`), a row per hook running, then `4
  waiting` in grey when any wait; Cancel, **Stop agents and quit** ⌘⌫ in coral, **Keep them
  working** ⌘Q solid blue. ⌘Q twice therefore never stops an agent.
- **Pure, in core** (`core::live`): from every vault's agents and running hooks, the rows, their
  order (waiting first, longest waiting first; then working; then hooks) and the words (`3 agents
  working · 4 waiting on you · 1 hook running`); whether ⌘Q asks.

## B. The window closed, oyez in the menu bar

- **Keep them working, or the close button:** the window hides (`NSApp hide`), oyez becomes an
  accessory app (no Dock icon, no app menu) and its status item appears. Nothing stops: the spaces
  live in the app (`window.rs`, each vault's workspace), not in the window.
- **Back:** a row of the menu, Open oyez, a banner clicked, or launching oyez again (GPUI's
  `on_reopen`): a regular app again, the window shown and active, the item gone.
- **The item:** a dot and a count for each of working, waiting and hooks running, none shown at 0;
  an empty ring when nothing runs. Updated when the agents or hooks change (observed, never polled).
- **Its menu:** the header line, the rows (a click opens oyez on that agent's pane, or on the
  task), Open oyez, Stop agents and quit.
- **Breathing:** each dot is a layer-backed view with a Core Animation opacity animation (at the
  board's 2.4 s breath, its ease and its floor), run by the window server: oyez does no work a frame.
  Still with Reduce motion. A row of the menu is a custom view (its dot breathes), which draws its
  own highlight and takes its own click.
- **Built on** `objc2-app-kit` (already a dependency; new features: the status bar, menus, views)
  and `objc2-quartz-core` (already built for GPUI, at the same version) for the animation.
- **Still stops them:** logging out, restarting, a crash, installing a new oyez. Said on the page,
  and in decisions.md; D is what would change it.

## C. Bring agents back at launch

- **Settings › Agents, a switch, off:** `Bring agents back at launch`. On, every space saved with
  an agent opens at launch, behind the window, and runs its resume command, so each agent is back
  in its pane, waiting on you. A turn cut short does not continue (§3).
- Drawn as a row of `oyez-settings-agents` before it is built.

## Tests first

- core: the rows' order and words; ⌘Q asks with one working or one hook, not with only waiting;
  the item's counts and its empty state.
- app: ⌘Q with a working agent opens the sheet naming it; with none, quits; ⌘Q in the sheet keeps
  them working; ⌘⌫ quits; the close button keeps them working; coming back shows the window. The
  macOS item itself is thin wiring over the pure parts, checked by hand (it needs a real menu bar).
- C: with the switch on, a relaunch (state from disk) resumes each pane that had an agent; off, as
  today.

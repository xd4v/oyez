# Changelog

Each version's entry opens with its headline, what a user would feel, at most 140 characters:
the what's-new banner and the update card say it, and the release's notes start with it. `cargo xtask release` refuses a
version whose entry is missing or has none.

## 0.3.0 · 2026-12-16
Every pane has a name you can say, search finds what agents drew over, and your board's hooks run where you can watch.

- Every terminal has a handle, four made-up letters beside what runs in it: `tamo claude`, `rizu nodemon`. Say it to your agent and it reads that pane by it.
- ⌘L copies the focused pane's address (`fix-auth/tamo`), or a file's path. ⌘-click a handle in a terminal to go to its pane.
- ⇧⌘F finds what a terminal showed earlier, even lines an agent has since drawn over, and says when (`2h ago`). They are kept across quitting, on this Mac only. ⌘K forgets them.
- When a task lands in a column with hooks, they run in a pane of its task: each step, its output as it comes, its time. One that fails turns the pane coral, with `send to claude ⌘L`, `copy` and `retry ⌘↵`.
- A run of hooks that failed, or that quitting cut short, comes back with oyez, ready to retry from where it stopped.
- Messages say what happened, then what to do, with `try again`, `open` or `copy output` where they help.
- What oyez can fix, it fixes and says nothing: an empty folder where a task's copy goes, a copy whose clone moved, a stale git lock.
- About oyez, in the app menu and ⇧⌘P, lists the licences of everything oyez is built from.
- oyez no longer reads trusted hooks or a saved layout from a `.oyez/` your vault's git holds, where a pull could change them, and says how to take it out.

## 0.2.0 · 2026-12-14
Update oyez in one click, nothing to download or drag. And ask an agent to start a task.

- Clicking *update* updates oyez, never a browser, never a DMG to drag. With Homebrew on your Mac it goes through Homebrew; a copy you downloaded moves to Homebrew the first time.
- Without Homebrew, oyez updates itself: it downloads the release, checks its checksum, Apple's signature and Gatekeeper, then puts it in place. If anything is off, nothing changes and the status bar says why, with *download*.
- Then `oyez 0.3 installed · restart` opens the new version in one click. With agents working, it asks first.
- Settings › General says how your copy updates.
- Ask an agent to create a task and start it: its space opens behind the window, its copies are set up, then the same agent, in the same profile, starts there and reads its task. Your agent asks you before each one; Settings › Agents › Agents open panes turns it off.
- From 0.1.x, this update still opens GitHub once: it is the last DMG you drag.

## 0.1.1 · 2026-12-14
Close the window and your agents keep working. oyez stays in the menu bar, and says which one waits on you.

- Quitting while an agent works asks first and names what it would stop: Stop agents and quit, or Keep them working.
- Keep them working closes the window and takes oyez out of the Dock. The menu bar keeps the line, `2 agents working · 1 waiting on you`, and a click opens any agent's pane.
- Settings › Agents › Bring agents back at launch (off unless you turn it on): each space that had an agent opens behind the window, its agent resumed and waiting on you.
- Hold ⌘ over a link and the status bar says where a click goes, before you click. An `http` link to another machine shows an open lock.
- Settings › Agents reads like the welcome: each agent once, a switch for each profile, what connecting does said once.
- oyez keeps your agents' connections up to date at launch, backed up as before. Nothing to reconnect by hand.
- When a newer oyez is out, hovering its line in the status bar shows what each release since yours brings.

## 0.1.0 · 2026-12-13
Never leave an agent waiting.

oyez is a native Mac workspace for running coding agents in parallel. Every task gets its own
terminals, branch and markdown file.

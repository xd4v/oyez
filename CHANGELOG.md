# Changelog

Each version's entry opens with its headline, what a user would feel, at most 140 characters:
the what's-new banner and the update card say it, and the release's notes start with it. `cargo xtask release` refuses a
version whose entry is missing or has none.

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

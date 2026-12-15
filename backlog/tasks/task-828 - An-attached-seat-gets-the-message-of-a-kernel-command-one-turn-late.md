---
id: TASK-828
title: An attached seat gets the message of a kernel command one turn late
status: Done
assignee: []
created_date: '2026-12-15T00:26:00Z'
updated_date: '2026-12-15T09:53:00Z'
labels:
  - agent:builder
  - performance
  - terminal-first
milestone: m-25
dependencies: []
priority: medium
ordinal: 1083000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found while fixing the empty frame after an edit (12-15). A terminal attached with ui.attach (a second seat, the web) gets the message of a command the kernel ran (paste, undo, yank) one turn late, so it gets a second frame that does change cells. Cause: handle() in crates/paw-core/src/kernel/reactor.rs ends with self.enter(0); the Done left for the client seat is taken only in that seat's next turn. Seat 0 is not affected. Take the seat's Done at the end of its input turn, before enter(0). This is core turn order: add tests for two seats.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A paste in an attached seat sends that seat one frame with its message, by a test of two seats on the manual clock
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 Each acceptance criterion is met, and the notes give its evidence
- [ ] #2 Tests: each change of behavior has a test (real keys for a UX change); tests are sealed and do not depend on time; prune-tests is applied
- [ ] #3 Checks pass: clippy 0 warnings, tlcheck, luacheck, fmtcheck, testlint, layers, apidoc check, Vale 0 alerts on changed Markdown
- [ ] #4 Docs: each page the change made untrue is fixed; the notes give the stale-docs search; generated files are generated, not edited
- [ ] #5 Architecture: a contract change is in the architecture documentation; a design change has a proposed ADR
- [ ] #6 Report: it starts with Changes for the orchestrator (file, place, exact edit), then commits, evidence, tests to run after the build, before and after screens for a UX change, owner questions
- [ ] #7 Hygiene: no ticket ids or backlog paths in tracked files; commit trailer; no process left running; paw-gui not touched
- [ ] #8 Orchestrator: merged on main; affected tests and the full suite pass; the changes for the orchestrator are applied
<!-- DOD:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
12-15 PO: not a duplicate of TASK-742 or TASK-813 (both Done): they fixed seat 0 and the empty frame. This one is the turn order of an attached seat. Run it with TASK-765 only after 765 merges: both touch the reactor and frame code.

Merged. Cause confirmed: handle() ends with enter(0), and the Done of an attached seat waited for a later turn in that seat. Fix: paw.seats.on_leave takes the Done of the seat that the kernel leaves; Reactor::enter marks the end of the turn as Lua work then. Test paw-tui remote: yy, p, u in an attached terminal each send one frame with the message (main: 2 frames at yy). Seat 0 unchanged (join test). Docs: the-order-of-a-turn.md step 2.
<!-- SECTION:NOTES:END -->

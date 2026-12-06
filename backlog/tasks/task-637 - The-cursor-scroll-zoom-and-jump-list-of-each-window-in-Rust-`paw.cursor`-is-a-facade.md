---
id: TASK-637
title: >-
  The cursor, scroll, zoom and jump list of each window in Rust; `paw.cursor` is
  a facade
status: Done
assignee: []
created_date: '2026-12-06T07:58:00Z'
updated_date: '2026-12-06T15:15:00Z'
labels:
  - agent:builder
milestone: m-23
dependencies:
  - TASK-636
priority: high
ordinal: 905000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
D1a of the plan of TASK-617 (ADR 0127, Rust draws and Lua describes). Size M. Read architecture/decisions/0127-rust-draws-and-lua-describes.md and the plan in TASK-617's notes. Guards are count tests with D0 (T.input, paw.api.kernel_calls); a bench row is an extra check, never time in a test.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 State per window and seat in Rust. `cursor.moved` and `view.scrolled` reach Lua only with a listener. No undo step. Suite unchanged.
- [ ] #2 Guard: a move with no listener delivers 0 events, with one listener 1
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
12-06 triage: TASK-569 (events to Lua by concern, one scoped change event) belongs with this ticket's rule that events reach Lua only with a listener: design the event shape here.

On main in merge ad9734b06e948 (2026-12-06), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

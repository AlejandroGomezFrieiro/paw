---
id: TASK-641
title: Registers, macros and the dot repeat in Rust
status: Done
assignee: []
created_date: '2026-12-06T07:58:00Z'
updated_date: '2026-12-07T09:57:00Z'
labels:
  - agent:builder
milestone: m-23
dependencies:
  - TASK-640
priority: high
ordinal: 909000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
D2b of the plan of TASK-617 (ADR 0127, Rust draws and Lua describes). Size M. Read architecture/decisions/0127-rust-draws-and-lua-describes.md and the plan in TASK-617's notes. Guards are count tests with D0 (T.input, paw.api.kernel_calls); a bench row is an extra check, never time in a test.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 `q`, `@`, `@@`, `.` and the registers in Rust; `paw.registers` facade. Macro tests unchanged.
- [ ] #2 Guard: `qa j j q @a`: 0 `key` calls; `.` after a built-in operator: 0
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
12-06 triage: take TASK-355 (each action declares how it joins dot repeat and undo) into this ticket.

TASK-355 was done in TASK-642 (the Joins type on each binding); 641 reads Joins for . and macros. ADR 0139 says the Done record carries the register and the keys for .

12-07: built (2 commits, +1293/-320); report in; under review.

12-07 review: sent back once (no real-key test through the kernel into a Lua command such as "aP and @:; "A append; large counts; setreg error for values JSON cannot hold; one u after a macro; ADR 0143 notes).

On main in merge ddf231224ca1f (2026-12-07), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

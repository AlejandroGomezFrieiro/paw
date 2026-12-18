---
id: TASK-837
title: >-
  An attached seat gets the native keys of the kernel only after a turn ends in
  its seat
status: Done
assignee: []
created_date: '2026-12-15T09:53:00Z'
updated_date: '2026-12-18T03:03:00Z'
labels:
  - agent:builder
  - performance
  - terminal-first
milestone: m-25
dependencies: []
priority: medium
ordinal: 1092000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found by the fix of the late message of an attached seat (12-15). paw.keymap.native.turn and keys_reader_set run only in the Lua end of a turn in seat 0. So each key of an attached seat goes to Lua until a turn ends in that seat (for example a request that waits). The new remote test moves the clock over the terminal's own connection to reach the kernel path.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The first key of a newly attached terminal that the kernel knows makes no Lua key call (a count, by a test of two seats on the manual clock)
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
12-18 merged (d58b30b). ADR 0212 accepted (amends 0203). Guard: paw-tui remote the_kernel_takes_the_first_key_of_a_terminal_that_attaches. Timers in other seats: TASK-882 (m-18).
<!-- SECTION:NOTES:END -->

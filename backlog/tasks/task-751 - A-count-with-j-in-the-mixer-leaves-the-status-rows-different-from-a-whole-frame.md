---
id: TASK-751
title: >-
  A count with j in the mixer leaves the status rows different from a whole
  frame
status: Done
assignee: []
created_date: '2026-12-09T22:26:00Z'
updated_date: '2026-12-10T07:32:00Z'
labels:
  - agent:worker
  - m-23
milestone: m-23
dependencies: []
priority: high
ordinal: 1019000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found by the work on TASK-745: 2j in the mixer (no undo needed) gives a move frame whose rows 23 and 24 (the status area) differ from the whole frame. A move frame with stale cells. Find which input of the status rows the move frame does not draw again (the count shown while it waits, the pending keys, the position text) and fix the cause.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 2j, 3k and 10j in the mixer give the cells of a whole frame on every row (a test, cell for cell)
- [ ] #2 The same with a count in the arrange view and in the roll
- [ ] #3 A mutation that drops the fix makes the test fail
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
On main in merge b31ea07ce7dcb1 (2026-12-10), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

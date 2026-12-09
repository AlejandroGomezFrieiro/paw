---
id: TASK-745
title: After u in the mixer, the next j goes to Lua as a key and not as a kernel move
status: Done
assignee: []
created_date: '2026-12-09T14:34:00Z'
updated_date: '2026-12-09T23:39:00Z'
labels:
  - agent:worker
milestone: m-23
dependencies: []
ordinal: 1013000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found by the TASK-731 fixes: after u in the mixer, the next j goes to Lua as a key instead of a kernel move. Check whether the undo of TASK-723 leaves the mixer record or the native shape stale, and fix the cause.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 u then j in the mixer gives 0 key and 0 render calls, and the cells equal a whole frame (tests/kernel_calls.lua)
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
Not reproducible at 09a1fbd (likely fixed when TASK-731 landed). Guard tests added: 8 rows of undo/redo then a move, cell for cell; a mutation that makes the native shape stale after an undo fails them. Follow-ups: TASK-751 (2j leaves the status rows stale, m-23), TASK-752 (mixer u in the kernel, m-18).

On main in merge daef4c3606ac7e (2026-12-10), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

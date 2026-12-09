---
id: TASK-715
title: The cursor on a lane row of the arrange view shows no caret
status: Done
assignee: []
created_date: '2026-12-08T11:05:00Z'
updated_date: '2026-12-09T00:17:00Z'
labels:
  - agent:worker
milestone: m-23
dependencies: []
ordinal: 983000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the review of the kernel's lane rows. In the arrange view, a lane row (volume, pan, send) with the cursor shows no caret, in the Lua frame and the kernel frame alike, so the user may not see where the cursor is on a lane. Show the cursor cell on a lane row as on a part row, in the kernel painter and in Lua while Lua still draws, with the same cells (parity).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A lane row with the cursor shows the cursor cell (real-keys test, before and after screens)
- [ ] #2 The kernel and Lua frames stay equal (tests/heads.lua parity)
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
On main in merge e21b4c0ac8f556 (2026-12-09), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

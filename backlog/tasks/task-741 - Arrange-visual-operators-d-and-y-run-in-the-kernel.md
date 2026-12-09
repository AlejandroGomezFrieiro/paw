---
id: TASK-741
title: Arrange visual operators d and y run in the kernel
status: Done
assignee: []
created_date: '2026-12-09T06:04:00Z'
updated_date: '2026-12-09T18:44:00Z'
labels:
  - agent:worker
milestone: m-23
dependencies: []
ordinal: 1009000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From TASK-723. After v or V in the arrange view, d and y still give 1 key call: Seats::step gives only actions in Mode::Visual. Add an operator on the visual region in the kernel, with one undo step and its message.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 v then d, and V then y, in the arrange view: 0 key calls, the same result as Lua (real keys)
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
On main in merge e607684ec12daa (2026-12-09), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

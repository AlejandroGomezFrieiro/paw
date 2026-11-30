---
id: TASK-468
title: 'Tests: master_role moves the master to an id that no part of the run has'
status: Done
assignee: []
created_date: '2026-11-30T09:45:00Z'
updated_date: '2026-11-30T10:51:00Z'
labels:
  - agent:worker
  - follow-up
milestone: m-17
dependencies: []
priority: high
ordinal: 735000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found by TASK-451. tests/master_role.lua sets MASTER = 7. In a suite run with only some words, an earlier round of the test made parts with ids 1 to 5, so the Lead part gets id 7 and the move of the master fails (it passes in the full suite). A test must not depend on what ran before it (lua-testing). Fix: pick an id above every part id of the project (or reset the ids at the start), and run the file alone and in an only run.
<!-- SECTION:DESCRIPTION:END -->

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
2026-11-30: a worker takes it on branch task-468-master-role-test-ids.

2026-11-30 report: master_role takes its id from T.move_master(), which picks an id above every id of the project and refuses a used one; a geometry test reads the screen first. only-runs pass. Read by me; merges after TASK-451.

On main in merge 4b9a9087c59 (2026-11-30), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

---
id: TASK-206.7
title: >-
  Untangle U7: one scene walk, typed paint ops, chain-syntax line head, paw-tui
  main split
status: Done
assignee: []
created_date: '2026-12-16T13:57:00Z'
updated_date: '2026-12-16T22:31:00Z'
labels:
  - agent:builder
  - untangle
  - size-M
  - crates
milestone: m-22
dependencies: []
parent_task_id: TASK-206
priority: high
ordinal: 1131000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Part U7 of the untangle run. The decision log and the area lists are in .orchestrator/untangle (the orchestrator gives the absolute path in the brief): decisions.md, and the area file named here. Do the fixes: area-crates.md Fix 8, 9, 10, 12, 14. Behavior stays the same, except bugs that the refactor fixes; no backward compatibility. Each fix removes the special cases that it makes unneeded. Own only the files of the part (decisions.md, table of parts). The cut mismatch of the scene walks may change a hit at a role's edge: test it.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Each named fix is done, or the report gives the reason to keep it; each Groma duplicate of the part is fixed or given a reason
- [x] #2 The full checks of the merge pass (suite, Rust tests, flake check); paw-gui is not changed (say if its build breaks)
- [x] #3 The docs and architecture lines that name a moved file or a changed contract are updated; Vale 0 alerts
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
Reviewed: F8 F9 F10 F12 F14 done; ADR 0196 accepted (typed paint ops; a bad op is an error, not dropped). Two scene bugs fixed with tests. paw-gui (paused) no longer builds at scene.rs 309-314, 701, 828, 857, 878: the port is for when the window is unpaused. Merge queued after U2.

Sent back: the flake check failed on the out-of-date api_schema.json (the paint ops change the schema); regenerate.

Merged (c71fae8). The merge restored crates/paw-mcp/src/api_schema.json after a modify/delete conflict with U3; removed on main in 9108dba. The merge queue now stops on a conflict.
<!-- SECTION:NOTES:END -->

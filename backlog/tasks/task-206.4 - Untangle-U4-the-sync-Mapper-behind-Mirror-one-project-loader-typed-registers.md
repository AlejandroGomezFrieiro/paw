---
id: TASK-206.4
title: >-
  Untangle U4: the sync Mapper behind Mirror, one project loader, typed
  registers
status: Done
assignee: []
created_date: '2026-12-16T13:56:00Z'
updated_date: '2026-12-16T19:11:00Z'
labels:
  - agent:builder
  - untangle
  - size-L
  - core
milestone: m-22
dependencies: []
parent_task_id: TASK-206
priority: high
ordinal: 1128000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Part U4 of the untangle run. The decision log and the area lists are in .orchestrator/untangle (the orchestrator gives the absolute path in the brief): decisions.md, and the area file named here. Do the fixes: area-core-session.md F1 to F8. Behavior stays the same, except bugs that the refactor fixes; no backward compatibility. Each fix removes the special cases that it makes unneeded. Own only the files of the part (decisions.md, table of parts). Remove the single-file JSON project format (decision in decisions.md): write a proposed ADR in .orchestrator/pending-arch for the file format change.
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
Reviewed: F1, F2, F4-F8 done; F3 typed snapshot deferred to U12 (Lua contract). The JSON project format is removed (ADR 0194 accepted). 3 bugs fixed with tests. Owner question about :recover <file> decided by the orchestrator: not now, the picker and paw.api.project_recover cover it.

Sent back 2026-12-16: the merge check's full suite failed in 22 parts (39 tests) that still save or load a project as a .json file.

Round 2: the full suite passed 235/235 on the tree merged with main; tests save and open folders (T.folder_text, T.json_copy); recent.tl now names a folder project by its folder (a bug the suite found); doctor writes to state_dir/recovery. Requeued after U5.

Merged (30dc06c). Flake check and full suite passed.
<!-- SECTION:NOTES:END -->

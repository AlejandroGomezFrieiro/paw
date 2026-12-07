---
id: TASK-680
title: >-
  Six suite parts use 90 to 205 s of CPU each, so under load they pass the 300 s
  limit
status: Done
assignee: []
created_date: '2026-12-07T00:46:00Z'
updated_date: '2026-12-07T05:06:00Z'
labels:
  - agent:builder
milestone: m-24
dependencies: []
priority: high
ordinal: 948000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Seen 12-07 after the slot fix: in the full suite the wait for a slot was 0 s, and the parts ran on CPU: nest 205 s wall / 204 s CPU, guides_render 187/186, guides_projects 120/120, project_folder 110/109, unsaved 101/101, midifile 89/89. Under a load of 20-35 on 24 cores, nest and guides_render pass 300 s on main's code as well, so merges fail without a code fault. A worker run of 'only nest' reported 13 s, which does not match 204 s: find out why first (other selection, groups, shuffle order, a cache warm from the part before?). Find where the CPU goes in each part (profile one run: engine renders, starts of paw, real waits on the manual clock, bakes, Teal compiles) and cut the cause, not the tests (TEST-LESSONS rules 7, 9, 10).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Each of the six parts uses under 60 s of CPU in the full suite, or is split into parts that each do, with the same rules guarded (lines and time before and after in the report)
- [ ] #2 The cause of the 13 s vs 204 s difference for nest is named and fixed or explained
- [ ] #3 No test is deleted without the test that now guards its rule named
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
On main in merge 7f7919f8065c5 (2026-12-07), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

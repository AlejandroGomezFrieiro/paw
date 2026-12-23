---
id: TASK-1017
title: >-
  A changed file that moves to unused/ is named at the save, and Esc asks before
  each long job stops
status: To Do
assignee: []
created_date: '2026-12-23T20:43:00Z'
labels:
  - agent:worker
  - ux
milestone: m-18
dependencies: []
priority: low
type: bug
ordinal: 1289000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Left from TASK-1008 (2026-12-23). (1) A clip is deleted or a part is renamed in paw, and its old file changes outside paw: :w moves the changed file to unused/ and says only "3 files that the project no longer uses went to unused/". No data is lost, but the user is not told that an outside edit is among them. (2) The question of Esc in an export names the files of the export only, and y also stops a render of a script that runs before it (runtime/lua/paw/export.tl). (3) Esc stops a portable copy (pack.tl) and the jobs of clips (media.tl) at once. (4) project_changed_files and project_changes overlap: one function that returns records is simpler. (5) tests/windows.lua, "buffers are listed, named and gone through", fails with the shuffle seed 54534, also on main.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The save names each file that changed outside paw and moves to unused/
- [ ] #2 The question of Esc names each render that y stops
- [ ] #3 Esc asks before it stops a portable copy or a job of clips
- [ ] #4 tests/windows.lua passes with the shuffle seed 54534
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

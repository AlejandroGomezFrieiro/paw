---
id: TASK-1028
title: >-
  Time in a subproject: takes, renders, tempo edits and the length of a nested
  block use the time of the subproject
status: Done
assignee: []
created_date: '2026-12-24T07:42:00Z'
updated_date: '2026-12-25T07:25:00Z'
labels:
  - agent:builder
milestone: m-25
dependencies: []
priority: high
ordinal: 1300000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found in the work on the cursor of a subproject (2026-12-24). The conversion between the window and the song has one owner in the kernel after that work. These places do not use it yet. The builder read them in the code and did not run them, so show each one first.
(1) A take that records in a subproject mixes beats of the window and of the song (views/arrange.tl, rec_start). (2) A render of the loop or of a selection in a subproject (render.tl, devices_keys.tl). (3) A block with its own tempo inside another subproject does not get its length from its own tempo (fit_blocks). (4) In a subproject that follows the song, inside one with its own tempo, the devices get the tempo of the song, a tempo edit goes to the map of the song, and nest.new takes tempo and meter from the song. (5) za draws the parts of a block with its own tempo by a constant shift, and the arrange playhead uses one rate for the whole window. (6) The seconds that the doctor seeks to.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A table shows each case on the old code, and which are real
- [x] #2 A take in a subproject with its own tempo is at the moment where it was played
- [x] #3 A render of a selection in a subproject has the sound of that selection
- [x] #4 Each real case is fixed, with a test
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [x] #1 Each acceptance criterion is met, and the notes give its evidence
- [x] #2 Tests: each change of behavior has a test (real keys for a UX change); tests are sealed and do not depend on time; prune-tests is applied
- [x] #3 Checks pass: clippy 0 warnings, tlcheck, luacheck, fmtcheck, testlint, layers, apidoc check, Vale 0 alerts on changed Markdown
- [x] #4 Docs: each page the change made untrue is fixed; the notes give the stale-docs search; generated files are generated, not edited
- [x] #5 Architecture: a contract change is in the architecture documentation; a design change has a proposed ADR
- [x] #6 Report: it starts with Changes for the orchestrator (file, place, exact edit), then commits, evidence, tests to run after the build, before and after screens for a UX change, owner questions
- [x] #7 Hygiene: no ticket ids or backlog paths in tracked files; commit trailer; no process left running; paw-gui not touched
- [x] #8 Orchestrator: merged on main; affected tests and the full suite pass; the changes for the orchestrator are applied
<!-- DOD:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Point 1 (a take in a subproject) moved to TASK-1016 (2026-12-24): the reviewer showed that a take lands at a wrong place.

Two more places, read in the code and not run (2026-12-24): the state lanes of a part of a subproject read beats of the song (session/statelanes.rs), and :region over a selection and the region at the cursor take beats of the window as beats of the song (regions.tl).

Merged on main (2026-12-25). Merge checks, the plugin suite and nix flake check pass. ADR 0284. The owner accepted that a few old songs with subprojects sound different at the open, with no message. Case d (za in place and the playhead of Lua) is not fixed here: TASK-1039. Other leftovers: TASK-1038, TASK-1040, TASK-1045.
<!-- SECTION:NOTES:END -->

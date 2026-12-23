---
id: TASK-983
title: >-
  Quiet saves and true words after a failure: plugin state, a cut-off save,
  init.lua, settle advice
status: In Progress
assignee: []
created_date: '2026-12-21T21:59:00Z'
updated_date: '2026-12-23T18:24:00Z'
labels:
  - bug
  - agent:builder
  - save
milestone: m-25
dependencies:
  - TASK-972
  - TASK-973
priority: high
ordinal: 1255000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the fifth song review, section 4 (the problem number in brackets).
1. [5] Open the song and :w with no edit: the state file of MODO BASS 2 gets a new md5. A :device.restart makes the project unsaved (:Pdiff shows 'loaded: 12 -> 13'). In the roll, :w says that a part has unsaved changes after all of them were undone. A save with no change writes no file, and a restart of a device is not an edit.
2. [10] After a kill in the middle of a :w, the next open says nothing. Say that the last save did not finish and name the way to get the edit back (<C-r>).
3. [11] An error in init.lua says that paw uses its defaults, then one line for each device whose extension the file would have loaded. Say once which extensions did not load and why, in place of 'not installed'.
4. [7] 'export again with settle=30' shows on a file exported with settle=30: read the value that was given. The 'stall: ...' and 'a handler of clip.added ran for more than 2 s' lines go to the log, and :messages gets a line only where the user can act.
5. [12] :w to a folder that does not exist fails after 20 s of work: check the folder first. :recover in a copy of a project offers the safety copy of the original: say whose copy it is.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Open and :w with no edit changes no file, with a stub plugin that gives a different state blob each time; a restart of a device leaves the project saved
- [ ] #2 A save that was cut off is named at the next open, with the key that brings the edit back
- [ ] #3 An error in init.lua gives one message that names the extensions that did not load
- [ ] #4 The advice about settle never names a value that was given
- [ ] #5 Item 5 has tests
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
Fourth symph review (2026-12-23): item 4 is confirmed again, each render still says "export again with settle=30".
<!-- SECTION:NOTES:END -->

---
id: TASK-634
title: The chord analysis updates from the change list, not the whole project
status: Done
assignee: []
created_date: '2026-12-06T07:26:00Z'
updated_date: '2026-12-06T10:44:00Z'
labels:
  - agent:builder
milestone: m-23
dependencies: []
priority: high
ordinal: 902000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Bench layers (617 report) shows about 100 M kernel instructions of each edit (x, dd, u: 157 to 227 M) in api:harmony_revision. harmony_update runs the whole chord analysis of the song again after each edit. Make the reading incremental: the session knows which clips and beats an edit changed (the change list of ADR 0120 / TASK-590 where it exists, else the revision of each clip), and only the windows of the song that these touch are read again; the keys of the song update from the changed windows. Result must equal a full analysis (oracle: full reading after random edits, property test). No time in tests: count work (windows analysed) or instructions.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 x, dd and u on the large bench project lose about 100 M instructions each: bench layers api:harmony_revision under 5 M for a one-note edit
- [ ] #2 A property test: after a random sequence of edits, undo and redo, the incremental reading equals a full reading
- [ ] #3 A test counts the windows analysed for a one-note edit: only the windows that the note touches
- [ ] #4 Loops and repeats, tempo changes, a drum part toggle and a part delete update the reading correctly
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
On main in merge 4ac009907290a (2026-12-06), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

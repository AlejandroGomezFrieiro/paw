---
id: TASK-1000
title: A new note never takes the pitch bend of the note that it replaces
status: To Do
assignee: []
created_date: '2026-12-22T03:34:00Z'
labels:
  - agent:builder
milestone: m-18
dependencies: []
priority: medium
ordinal: 1272000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found at the second review of TASK-994, on main too. The kernel gives a new note the next free id of the clip, which can be the id of a note that was just removed. Note B has a pitch bend of its own; paste note A over it at the same place (vy, 08l, P in the roll): the new note takes the id of B and keeps the bend of B. Lyric and articulation come from A. After cc nothing carries over, for the delete removes the bend first. Look for each kind of data that is kept by note id (expression, ties, selections, marks, data of extensions in meta).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A paste over a note with a pitch bend gives a note with the bend of the pasted one, or none
- [ ] #2 Each kind of data that a note id names is covered by one rule in the model, not by each command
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

---
id: TASK-1001
title: A bounce that stops in a longer turn leaves the clips as they were
status: To Do
assignee: []
created_date: '2026-12-22T05:56:00Z'
labels:
  - agent:builder
milestone: m-18
dependencies: []
priority: low
ordinal: 1273000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From TASK-992 (the full text is in its report). A script that edits and then calls paw.bounce over a range in the same turn, and the bounce stops: the edit stays, but the clips stay cut and muted. One undo takes back all. A bounce from the keys is right. It needs a mark in the open undo step, or a render from a changed copy of the project.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 After an edit and a bounce that stops in one turn, the edit is there and no clip is cut or muted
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

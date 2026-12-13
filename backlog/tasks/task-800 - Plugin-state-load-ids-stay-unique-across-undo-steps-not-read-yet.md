---
id: TASK-800
title: Plugin state load ids stay unique across undo steps not read yet
status: To Do
assignee: []
created_date: '2026-12-13T23:06:00Z'
labels:
  - agent:builder
  - bug
  - undo
milestone: m-18
dependencies: []
priority: low
ordinal: 1055000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the TASK-382 review (12-14): next_load_id now reads history.states(), but steps of an undo file that are not read yet hold a default project, so their load ids are not seen and an id can repeat. Options: keep the load ids in the undo file index (format change: ADR), or match a read back on more than its id (the step it belongs to). Design first, pick one, then build.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A load id never repeats one in any step of the undo file, read or not (test across two sessions with unread steps)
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

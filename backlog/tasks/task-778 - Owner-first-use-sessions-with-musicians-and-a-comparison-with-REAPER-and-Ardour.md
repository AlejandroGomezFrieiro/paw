---
id: TASK-778
title: >-
  Owner: first-use sessions with musicians and a comparison with REAPER and
  Ardour
status: To Do
assignee: []
created_date: '2026-12-13T08:48:00Z'
updated_date: '2026-12-15T01:01:00Z'
labels:
  - owner
  - terminal-first
  - ux
milestone: m-25
dependencies: []
priority: medium
ordinal: 1033000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Split out of TASK-767 and TASK-768 on 12-13: agents cannot run sessions with people or drive other DAWs by hand. The owner runs a first-use session with new and experienced keyboard users (where they needed help), and a session of the same musical result in REAPER and Ardour on the same machine (completion time, mistakes, the actions). The agents of 767 and 768 prepare the scripts, the fixture songs and the forms, and read the results.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Notes of at least one first-use session and one comparison session are in backlog/docs, with where users needed help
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
12-15 PO: the owner runs this ticket, so it has no agent label (by design). It is not a slot for an agent.
<!-- SECTION:NOTES:END -->

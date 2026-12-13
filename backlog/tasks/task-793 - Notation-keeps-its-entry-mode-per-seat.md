---
id: TASK-793
title: Notation keeps its entry mode per seat
status: To Do
assignee: []
created_date: '2026-12-13T19:17:00Z'
labels:
  - agent:worker
  - notation
milestone: m-18
dependencies: []
priority: low
ordinal: 1048000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From TASK-787 (12-13): view.push and view.repitch are fields of the shared notation view table, so two seats in notation share PUSH and REPITCH and the mode pill of one seat can show the other's. The piano roll already keeps its pencil per seat.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A two-seat test: PUSH in one seat leaves the other at INSERT (real keys), with a mutation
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

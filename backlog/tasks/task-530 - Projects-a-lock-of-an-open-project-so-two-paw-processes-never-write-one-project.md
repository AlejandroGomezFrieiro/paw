---
id: TASK-530
title: >-
  Projects: a lock of an open project, so two paw processes never write one
  project
status: Done
assignee: []
created_date: '2026-12-01T00:03:00Z'
updated_date: '2026-12-06T09:15:00Z'
labels:
  - agent:builder
milestone: m-18
dependencies: []
priority: medium
ordinal: 798000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Split from TASK-519. A lock file in the project folder (or another mechanism): a second paw that opens the project gets a clear message and opens it read-only or refuses; a stale lock of a dead process is taken over. A new contract: an ADR first.
<!-- SECTION:DESCRIPTION:END -->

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
12-06 triage: done by seats. A second paw on an open project joins it as a seat of the first process (docs/explanation/about-seats.md; paw-tui test a_second_paw_on_an_open_project_joins_it_as_a_seat...), so two processes never write one project.
<!-- SECTION:NOTES:END -->

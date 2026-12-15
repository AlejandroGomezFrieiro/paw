---
id: TASK-845
title: paw.limit.named makes about six kernel calls for each callback
status: To Do
assignee: []
created_date: '2026-12-15T22:21:00Z'
labels:
  - agent:builder
  - performance
milestone: m-18
dependencies: []
priority: low
ordinal: 1100000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found by the piano roll open work: paw.limit.named makes about six kernel calls for each callback, about 1.4 M instructions on Enter in a clip. This is safety code (the time limit of a callback, ADR 0124): keep its guarantees and cut the calls. Profile first.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Enter on a clip spends at least 1 M fewer instructions in paw.limit.named, 3 runs, and the tests of the time limit pass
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

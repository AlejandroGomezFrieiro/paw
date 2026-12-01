---
id: TASK-575
title: Lua test pairs that one table test can hold
status: To Do
assignee: []
created_date: '2026-12-01T18:36:00Z'
labels:
  - agent:builder
  - tests
milestone: m-18
dependencies: []
priority: low
ordinal: 843000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Follow-up of TASK-564: the pairs it listed for a read test by test: window_state, selection_sets, the 'm makes a set apart' tests of selection_views, drums and notation, and audition. Merge only where the tests check one behaviour with different inputs (prune-tests rule); also replace the plugstate local write_wav wrapper with T.write_wav. TASK-564 found that most survey clusters were distinct behaviours: read each test first.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Each pair is merged or the report says why it checks two behaviours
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

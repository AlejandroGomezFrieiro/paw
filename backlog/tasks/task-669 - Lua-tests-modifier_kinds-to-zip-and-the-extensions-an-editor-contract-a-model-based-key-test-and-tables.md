---
id: TASK-669
title: >-
  Lua tests modifier_kinds to zip and the extensions: an editor contract, a
  model-based key test and tables
status: Done
assignee: []
created_date: '2026-12-06T15:04:00Z'
updated_date: '2026-12-06T18:52:00Z'
labels:
  - agent:builder
milestone: m-24
dependencies: []
priority: high
ordinal: 937000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Brief: .orchestrator/briefs/TESTCUT-E.md
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The files of the brief have about 960 tests (from 1757); the model-based key test and the editor contract are in tests/tools
- [ ] #2 Each removed or merged test is listed in the report with the test that now guards its rule; no rule is left unguarded unless the report names it
- [ ] #3 merge-check passes; the CI shape (shuffled, 4 cores) passes for the changed parts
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
Merged on main 2026-12-06. Remaining work: TASK-674 (paw-core) and TASK-675 (other crates); order-dependent files TASK-677; guidance TASK-673.
<!-- SECTION:NOTES:END -->

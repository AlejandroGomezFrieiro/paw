---
id: TASK-628
title: What the resident memory of a test part is made of
status: In Progress
assignee: []
created_date: '2026-12-02T19:09:00Z'
updated_date: '2026-12-13T15:41:00Z'
labels:
  - agent:worker
milestone: m-24
dependencies:
  - TASK-620
  - TASK-626
priority: high
ordinal: 896000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
TASK-615 follow-up. A full PAW_TEST_MEMLOG run after the Teal load change and paw's allocator, with and without mimalloc's purge delay; the runner gives the idle collector job its time between tests (paw.collector.settle). Gives the numbers for the suite limits.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A table per heavy part: Lua heap live and peak, freed memory the allocator keeps, the rest
- [ ] #2 Proposed values for PAW_TEST_MEMORY and PAW_SUITE_HEAVY with the reason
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

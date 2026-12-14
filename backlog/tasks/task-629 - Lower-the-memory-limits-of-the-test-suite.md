---
id: TASK-629
title: Lower the memory limits of the test suite
status: Done
assignee: []
created_date: '2026-12-02T19:09:00Z'
updated_date: '2026-12-14T00:20:00Z'
labels:
  - agent:worker
milestone: m-24
dependencies:
  - TASK-628
priority: high
ordinal: 897000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
TASK-615 follow-up. PAW_TEST_MEMORY (4 GB) and PAW_SUITE_HEAVY (1.5 GB) go to the numbers that the measurement ticket gives.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The full suite passes three shuffled runs at the new limits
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
12-13 from TASK-628: set PAW_TEST_MEMORY to 2 GB and PAW_SUITE_HEAVY to 1.1 GB now; to 500 MB after the export test is shortened (new ticket). Never below 1.5 GB for PAW_TEST_MEMORY (1.1 GB failed once on export).

12-14: merged (3 shuffled seeds green; merge check all passed).

12-14: heavy threshold 500 MB merged after the export test change.
<!-- SECTION:NOTES:END -->

---
id: TASK-543
title: Missed-wake check still races a render worker's ring under load
status: Done
assignee: []
created_date: '2026-12-01T10:17:00Z'
updated_date: '2026-12-01T19:00:00Z'
labels:
  - agent:builder
  - bug
  - flake
milestone: m-21
dependencies:
  - TASK-544
priority: high
ordinal: 811000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
TASK-419 is Done, but on 2026-12-01 the merge of TASK-537 failed tests/guides.lua 'make music 5' with '1 missed wakes: a worker did not ring when its work ended' under a loaded machine (the suite of the merge, 220 parts). The same test passed alone right after. Find the remaining race between the end of a render worker's work and its ring, and make the check exact.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The race is named, with the interleaving that gives the false missed wake
- [ ] #2 A deterministic test reproduces it on the old code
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
2026-12-01: part of TASK-544 (the jobs seam); TASK-544 names this race and closes it.

2026-12-01: the race is named in ADR 0114 (proposed). Test kernel::turn_tests::the_end_of_a_job_found_a_turn_before_its_ring_is_no_missed_wake_even_when_the_ring_lags_a_turn fails with the old check and passes on task-544-jobs-seam.

2026-12-01: closed by TASK-544 (merge on main). The race is named in ADR 0114. The test kernel::turn_tests::the_end_of_a_job_found_a_turn_before_its_ring_is_no_missed_wake_even_when_the_ring_lags_a_turn is in crates/paw-core/src/kernel/turn_tests.rs and fails on the old check.
<!-- SECTION:NOTES:END -->

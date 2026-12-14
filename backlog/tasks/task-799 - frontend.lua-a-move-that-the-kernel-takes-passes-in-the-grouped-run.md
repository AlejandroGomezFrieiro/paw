---
id: TASK-799
title: frontend.lua 'a move that the kernel takes' passes in the grouped run
status: Done
assignee: []
created_date: '2026-12-13T22:44:00Z'
updated_date: '2026-12-14T03:56:00Z'
labels:
  - agent:worker
  - bug
  - flake
  - tests
milestone: m-24
dependencies: []
priority: high
ordinal: 1054000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found 12-14 by the CI work: in the grouped release run (PAW_TEST_GROUPS=1) tests/frontend.lua failed at :195 (seed 3) and :183 (seed 7); 7 reruns of the group passed. Suspect a worker or timer that freeze.lua leaves. Find what the earlier part leaves (T.fresh should put it back), fix the leak, not the test.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The leftover state is named with file:line
- [ ] #2 The grouped run passes under seeds 3 and 7 three times each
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
12-14: merged (runner leaks: size guard, advance_until hang; engine meters snap to 0 under METER_FLOOR; merge check all passed).
<!-- SECTION:NOTES:END -->

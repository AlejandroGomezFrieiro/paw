---
id: TASK-536
title: >-
  Tests and benches from the overnight batch: scene_parity order, lesson 18
  poll, out2 removal, note sets at 10k notes
status: Done
assignee: []
created_date: '2026-12-01T06:20:00Z'
updated_date: '2026-12-14T15:34:00Z'
labels:
  - agent:worker
  - follow-up
  - tests
milestone: m-24
dependencies: []
priority: medium
ordinal: 804000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Small test follow-ups of the reports of TASK-447, 289, 308 and 513. All are tests or benches, no behavior change.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 tests/scene_parity.lua 'a set of clips and a set of notes are their drawing' passes under suite.sh only, as in the full suite (TASK-447 report); the cause is a state an earlier test leaves
- [x] #2 The tutor check of lesson 18 step 1 does not see the devices view before the inspector (TASK-289 report)
- [x] #3 A test covers the how-to sentence that deleting the out2 field plays the pair on the device's own part again (TASK-308 report)
- [x] #4 A bench of a note set on 10k notes is in bench/, and its counts are in the notes (TASK-513 report)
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
12-06 triage: moved to m-24 (no flaky or order-dependent tests before the release).

12-14 merged: scene_parity passes alone and in the shuffled merge check (no repro); lesson 18 step 1 already checks the inspector; out2 delete has a real-keys Lua test (mutation fails); bench/note_set.lua: g/ on 10k notes median 134 ms, 1250 notes 28 ms, at load about 45 (to measure again on an idle machine).
<!-- SECTION:NOTES:END -->

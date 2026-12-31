---
id: TASK-1080
title: >-
  Notation: a staff that two players share edits and prints as a musician
  expects
status: To Do
assignee: []
created_date: '2026-12-31T04:03:00Z'
labels:
  - extensions
  - agent:builder
milestone: m-29
dependencies:
  - TASK-1053
priority: medium
ordinal: 1352000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found in the last check of the table of signs. On a staff with a2, the key for a slur writes no slur: the operator runs for each player and each run writes for both, so the second takes the slur away. The command :notation.slur is right. When only the first player has a dynamic, the staff prints a2 and the dynamic, so the second player also reads it.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The slur key on an a2 staff writes one slur for both players, and one u takes it away
- [ ] #2 Each operator that runs for each player of a shared staff has a test
- [ ] #3 A bar where the two players have different dynamics does not print a2
- [ ] #4 The message of an edit says if it was for both players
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

---
id: TASK-806
title: utau sings in the piano roll
status: To Do
assignee: []
created_date: '2026-12-14T10:18:00Z'
labels:
  - agent:builder
  - utau
milestone: m-25
dependencies:
  - TASK-804
  - TASK-805
priority: medium
ordinal: 1061000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Step 4 of 6. Vocal editor plan (ADR 0172, accepted 12-14). The design, the keys and the tests are in .orchestrator/reports/TASK-794.md part 6 and ADR 0172. Owner 12-14: c stays the change operator on a sung clip (lyrics on \w); a phoneme start moves in ticks (not ms).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A vocal clip opens in the roll and sings: the payload per phonemizer mode (words with +, syllables) is right in a table test with no engine; phoneme starts in ticks; checked once with the engine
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

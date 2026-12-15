---
id: TASK-822
title: Real-key checks of focus, pending, K, ? and Esc, and resize
status: Done
assignee: []
created_date: '2026-12-14T22:13:00Z'
updated_date: '2026-12-15T17:54:00Z'
labels:
  - agent:worker
  - ui
  - test
milestone: m-25
dependencies: []
priority: medium
ordinal: 1077000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Rest of AC3 of the visual hierarchy ticket. On the dense song, check by real keys that each state shows and goes away cleanly.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 One real-key test each for a pending count and operator, K, ?, Esc and a resize on the dense song; no stale hint stays after each
- [x] #2 With remapped keys the path to help names the new key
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
12-15 PO: start after TASK-821 is on main. The test strings of both overlap.

Report in: six real-key tests on the dense song (pending count and operator, K, ?, Esc after each waiting key, resize, remapped ?); no product bug found; two mutations each failed a test. Queued for merge after 622.

Merged. Six real-key tests in tests/heads.lua on the dense song; no product bug found.
<!-- SECTION:NOTES:END -->

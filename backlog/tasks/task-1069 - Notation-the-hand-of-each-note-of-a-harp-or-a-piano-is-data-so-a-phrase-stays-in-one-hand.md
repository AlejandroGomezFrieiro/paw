---
id: TASK-1069
title: >-
  Notation: the hand of each note of a harp or a piano is data, so a phrase
  stays in one hand
status: To Do
assignee: []
created_date: '2026-12-30T16:40:00Z'
updated_date: '2026-12-30T22:02:00Z'
labels:
  - extensions
  - agent:builder
milestone: m-29
dependencies:
  - TASK-1056
documentation:
  - backlog/docs/designs/professional-notation.md
priority: medium
ordinal: 1341000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From TASK-1048 (2026-12-30): split_hands in score.lua decides for each note, so a harp phrase of the opera jumps between the staves. Bundle 11 of the design.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The harp of the opera scene keeps each phrase in one hand, and a key moves a selection to the other staff
- [ ] #2 A harp run keeps its hand for a beam group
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
Gate (owner, 2026-12-30): terminal and keys first. Each feature works in cells with no pictures, by operators, text objects, popovers and Ex, with count, . and u, before the engraved page.

From the work on cut clips (2026-12-31): 34 of 93 cuts of the harp at a barline change the drawn score, because the hand is chosen from the notes near it. A hand kept on the note cures it. Test: S at each barline of the harp in an opera score gives the same page.
<!-- SECTION:NOTES:END -->

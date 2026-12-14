---
id: TASK-811
title: >-
  The value keys of the mixer, piano roll and takes say what changed, in the
  words of their undo
status: To Do
assignee: []
created_date: '2026-12-14T15:22:00Z'
updated_date: '2026-12-14T18:52:00Z'
labels:
  - agent:worker
  - ux
milestone: m-18
dependencies: []
priority: low
ordinal: 1066000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Follow-up of the change messages (12-14). Part volume and pan keys in the arrange view and the kernel x on a clip now say the new value, with the same words as their undo step (common.change_parts). Still with the old words: the mixer, piano roll and take value keys, and the Lua fallback of x (dic). The UI review also asked for the bar range of a deleted clip (5.1 to 9.1); the kernel has no bar-and-beat text for that edit yet.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Each value key of the mixer, roll and takes says the new value and u says undid with the same words, by real keys; x names the bar range of the clip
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
12-14 also from the review of TASK-803: the header comment of part_kinds.lua does not list the singer field of a kind.
<!-- SECTION:NOTES:END -->

---
id: TASK-483
title: >-
  Curve editor CE1: the picture and the selection (points, rings, band, value
  lines in the strip; a set of points, m, text objects, zf zF zn, K; the
  controller lane in the roll)
status: To Do
assignee: []
created_date: '2026-11-30T15:29:00Z'
updated_date: '2026-12-11T21:29:00Z'
labels:
  - agent:builder
  - ux
milestone: m-19
dependencies:
  - TASK-513
priority: medium
ordinal: 751000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Part 2, 3 and 7 (controller lane) of the design. Design: backlog/docs/designs/curve-editor.md (approved 2026-11-30).
<!-- SECTION:DESCRIPTION:END -->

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
2026-11-30: builder started (CE1).

2026-11-30: stopped at the start; the owner keeps the focus on m-10, m-15, m-16 and m-17.

2026-11-30: depends on SS1 (ADR 0097). In the curve editor, m adds or removes a point in visual mode (vm on a point); in normal mode m stays the mark key. CE1 builds the kind point with paw.selection.kind.

12-07: the worktree went; its uncommitted work is a WIP commit on its branch (not reviewed).
<!-- SECTION:NOTES:END -->

---
id: TASK-725
title: The canvas paint as a surface maker
status: To Do
assignee: []
created_date: '2026-12-08T21:03:00Z'
updated_date: '2026-12-13T08:47:00Z'
labels:
  - agent:builder
milestone: m-18
dependencies:
  - TASK-649
ordinal: 993000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
D6b, step 6 of the design of D6 (ADR 0154, decision 8). The paint(self, g, ctx) of a view becomes a maker through an adapter in paw.canvas: one picture node, and g:box for boxes. buf:surface, View.surface: boolean and paint_surfaces go. grid::Strip draws the picture of a kept surface in a terminal that shows images. The painting views of the repository change in the same branch: doctor, mixdiag, notation, undotree, utau, vinput and effect_windows. The meters of the mixdiag painted report are the first user of level 3.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A frame with no change calls paint 0 times, and a resize calls it once (tests/surface.lua)
- [ ] #2 The mixdiag meters update on level 3 while the song plays, under the budget
- [ ] #3 Each painting view of the repository updates on its own input and on a change of its data, with a test
- [ ] #4 No buf:surface is left (rg 'buf:surface' is empty)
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
12-13 owner: moved out of m-23 to after m-25 (stability first).
<!-- SECTION:NOTES:END -->

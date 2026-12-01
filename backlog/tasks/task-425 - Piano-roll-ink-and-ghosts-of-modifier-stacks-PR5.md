---
id: TASK-425
title: Piano roll ink and ghosts of modifier stacks (PR5)
status: Done
assignee: []
created_date: '2026-11-29T11:39:00Z'
updated_date: '2026-12-01T12:35:00Z'
labels:
  - agent:builder
  - ux
  - bundle
milestone: m-10
dependencies:
  - TASK-75.4
priority: high
ordinal: 518000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Bundle PR5 of the piano roll design (backlog/docs/designs/piano-roll.md, part 18 "Ink and ghosts"; the owner approved the design and its recommendations on 2026-11-29). Bundle PR5, the user interface of M5. Milestone m-5, inside TASK-75.5. Label `agent:builder`. Size M. Read the design first: its golden screens are the targets, blessed in tests/roll_ux.lua with a real-key test beside each.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The layers and glyphs of "The layers".
- [x] #2 `\m` with the default of Q11. The refusals of the look `played`.
- [x] #3 `K` on a ghost names the entry and the source note. `K` on ink adds what it plays.
- [x] #4 The fold includes the rows of the result. The played velocity is a tick in the velocity lane.
- [x] #5 The legend line (`paw.opt.roll_legend`).
- [x] #6 Golden screens `stack-80` and `stack-120`, and a test of the refusal.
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
2026-11-30 PO: waits on TASK-75.4 (M4, m-10). Recommendation: move it to m-15 when M4 is scheduled; no milestone is changed now.

2026-12-01: moved to m-10. The roadmap puts this bundle before LOCK, and the rework (m-10, m-16, m-17) ends at LOCK; the owner agreed to move the LOCK tickets into a focus milestone.

2026-12-01: builder spawned on the M5 branch.

2026-12-01: reported, all six ACs met (ghosts ░, ✕ dropped, ▔ velocity tick, \m looks with refusals, K on ghosts, legend; goldens stack-80/120); bench j 11.5/15, l 12.4/15. ADR 0113 proposed. Decided: the legend count stays in memory; echo ticks stay in the velocity lane. paw-scene NoteProps gained dropped (serde default); the window ignores it. rust-skills not loaded for that one field: accepted. Merge after TASK-75.5.

On main in merge d7998931253c6 (2026-12-01), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

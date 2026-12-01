---
id: TASK-522
title: 'Selections as sets: the pointer, the scene and the screens (SS1b)'
status: Done
assignee: []
created_date: '2026-11-30T21:54:00Z'
updated_date: '2026-12-01T01:21:00Z'
labels:
  - agent:builder
  - ux
  - bundle
milestone: m-10
dependencies:
  - TASK-513
priority: high
ordinal: 790000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The rest of SS1 (TASK-513, ADR 0097), split off as the design allowed. A plain click on a clip opens visual mode (design part 3.3); the notes the pointer chooses in the roll go into the set as note ids, with the drags; paw.frontend.chosen_clips, chosen_notes, chosen_refs, chosen_text and the picked store go. The scene summary Modal.selection (the span of the set with made), the prop mark, the fills selection, the theme VisualPrimary, scene_parity, golden screens at 80x24 and 120x40. The pages ex.md, mouse.md and lua-views.md. A bench of a key in the roll with 10k notes and a set. The moves of paw.controls stay for SS4.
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
2026-12-01: the SS1 builder continues here, based on the SS1 branch; merges main when SS1 lands.

2026-12-01: reported; ADR 0105 proposed. Decided: a plain click enters visual mode (design 3.3), Esc leaves. In review.

2026-12-01: review: merge after a short round (doc comment of band, comments, per-gesture notes in the roll mouse, stamp test).

2026-12-01: round 2 done (drag reads notes once, choose_grabbed by ids: release 110->27 ms). Merge queue after SS1, full suite.

2026-12-01: regression fix cherry-picked from SS2 (a set of one member marks no primary; ruler, time_axis, roll_ux).

On main in merge ea5c0c22d4fb (2026-12-01), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

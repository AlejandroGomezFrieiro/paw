---
id: TASK-513
title: >-
  Selections as sets: the model and the keys in the arrange view and the piano
  roll (SS1)
status: Done
assignee: []
created_date: '2026-11-30T20:21:00Z'
updated_date: '2026-12-01T00:57:00Z'
labels:
  - agent:builder
  - ux
  - keys
  - bundle
milestone: m-10
dependencies: []
priority: high
ordinal: 781000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Bundle SS1 of the selection design backlog/docs/designs/selection-sets.md (ADR 0097). The acceptance criteria are in the TASK-500 report part 1; copy them here at the start.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 `paw.selection` (layer input) with the records `Selection`, `Member`, `ObjectRef` and the enums of family and shape; Teal, no `any`; one module owns the region (DP7): `keymap.tl` Visual and the region code, `paw.frontend.chosen_*` and the `Region.clips/notes/nodes/visual/object` fields go.
- [ ] #2 The set lives on the subject of an editor and is shared by its windows while `editor_follow` is on; else on the window; `gv` per place. Test: two windows of one clip (roll and event list, or two rolls) show one set with real keys.
- [ ] #3 Visual-mode keys `m`, `Backspace`, `,`, `]m` `[m`, `gv`, `K` on a set, in the arrange view (clips, ranges, parts) and the piano roll (notes, ranges), each with its message (design part 8). The pointer (click, Ctrl, Shift, box) edits the same set.
- [ ] #4 `paw.keymap.operator` gets the set; `each = true` per member, last to first; every operator, value key and `:'<,'>` command on a set is one undo step named with the count. Every caller of `keymap.selection()` (52) moved; a lint refuses the old names.
- [ ] #5 Status chip, mode name (`vic` says VISUAL), hints; scene `Modal.selection` summary, prop `mark`, fills `selection`, theme `VisualPrimary`; `tests/scene_parity.lua` and golden screens at 80x24 and 120x40.
- [ ] #6 Docs: grammar.md (visual mode, a new section on sets), key-rule.md, ex.md (`'<,'>`), mouse.md, lua-views.md, apidoc; ADR 0097 items to Current.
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
2026-11-30: builder started, based on the PR8 branch (it lands soon); merge main once PR8 is on main.

2026-11-30: ACs 1-4 built; the pointer, the scene and the screens split off as TASK-522. In review.

2026-11-30: review: fix first (a set of several ranges loses register data; a note set fetches all notes ~5 times per paint). Decided: one register value of pieces (design 5.1) or a clear refusal; cache the placed set per turn; a loud error for old operators. Sent back.

2026-12-01: review fixes done (register of pieces, part 5.1 paste, placed set cached per turn, loud break). Merge queue after TASK-458.

On main in merge 6507311c3c0c (2026-12-01), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

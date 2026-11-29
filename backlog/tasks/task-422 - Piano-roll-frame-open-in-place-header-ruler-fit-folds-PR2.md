---
id: TASK-422
title: 'Piano roll frame: open in place, header, ruler, fit, folds (PR2)'
status: Done
assignee: []
created_date: '2026-11-29T11:39:00Z'
updated_date: '2026-11-29T19:47:00Z'
labels:
  - agent:builder
  - ux
  - bundle
milestone: m-15
dependencies:
  - TASK-421
priority: high
ordinal: 515000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Bundle PR2 of the piano roll design (backlog/docs/designs/piano-roll.md, part 18 "The frame of the roll"; the owner approved the design and its recommendations on 2026-11-29). Bundle PR2. Milestone m-15. Label `agent:builder`. Size M. Read the design first: its golden screens are the targets, blessed in tests/roll_ux.lua with a real-key test beside each.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 `Enter` opens the roll in the window of the arrange view, and `<C-^>` returns. `paw.opt.roll_open = "split"` keeps the split.
- [ ] #2 The header is one row: subject, take, stack, look, fold, the note at the cursor, the grid.
- [ ] #3 The ruler uses the compositor of ADR 0041: rows `bars` and `chords`, the chord names over `bars` under 30 rows, the namespace `roll.clips` for the clip edges, `rulerrows` for each window.
- [ ] #4 The toolbar shows only in the graphical window and on `\T`.
- [ ] #5 The fit of time and pitch at open and on `zx`, by the four steps of "The fit of time and pitch". `zM` `zR` `za` `zK` fold the rows. A fold is window state, saved in `screen.json`, and not an undo step.
- [ ] #6 A message goes at the next key (P17).
- [ ] #7 The empty clip, the small window and the clip of another kind show the states of "Errors and empty states".
- [ ] #8 Golden screens `open-80`, `open-120`, `visual-80`, `empty-80`, `small-40`. A key test for each fold key, and one for `<C-^>`.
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
From the PR1 review (2026-11-29), do in PR2:
- motion.tl: the by and press functions call the grid parameter grid_of. Rename it to g, as the other motions do.
- = puts notes on the song's grid, but :quantize (notes.lua, musicops) keeps its own grid. Make both use paw.timegrid, and remove the gridlint exception.
- 5w with only 2 notes left stops on the last note. Add a test of this.
- In bench/roll.lua, the max time of w is 18.8 ms, above the 15 ms budget. Find the cause (sort or GC), or write the max in RESULTS.md.
- paw-scene NoteProps and role_props.d.tl do not list the new note prop late. Add it to role_props.d.tl now. NoteProps waits until the window is resumed.

PO 2026-11-29: built, waiting for the merge (behind the merge chain).

2026-11-29: the merge of main is done (the kernel quantizes on the song's grid lines, c119bb60); all 8 criteria met by the report; in review.

2026-11-29 review: sent back. Hard: zM on an empty clip leaves no rows and the roll fails; per-window rulerrows has no setter (AC3); the small-window message contradicts itself; a keys.md sentence on <C-w>c is not true. Also: quantize sends one line per step (O(span)); it moves to O(notes). The same builder fixes them.

2026-11-29: every review finding is fixed (d23671bf): zM on an empty clip refuses and the rows keep C4; :roll.rulerrows sets the ruler rows of one window; the small-window message; keys.md; quantize sends only the lines near each note; za, zx, musicops and the empty hint. ADR 0062 revised (it extends 0049 and amends 0041). A short review of the fixes runs.

2026-11-29 review of the fixes: merge, no hard findings. Four small items go to the builder before the merge: a key test of the C4 fallback row, the empty hint clamped to the grid, the 1/64 floor only when no line comes before the end, a doc line.

2026-11-29: the four small items are in (552dc9cf): a key test after zM and a delete of every note, the empty hint clamped to the grid, the 1/64 floor only with no line before the clip end (a Rust test keeps a short note short), the doc line. Merge checks run.

On main in merge ce19b5d1 (2026-11-29), set Done by tools/board-sync.sh.

2026-11-29: merged (ce19b5d1). ADR 0062 accepted. Not done here: take, stack and look in the header (PR3, PR6); the bench number for w. Follow-up for the owner's UX list: in the piano roll lesson, step 14 opens the input list over the panel, so 'step N of M' is hidden while it is open.
<!-- SECTION:NOTES:END -->

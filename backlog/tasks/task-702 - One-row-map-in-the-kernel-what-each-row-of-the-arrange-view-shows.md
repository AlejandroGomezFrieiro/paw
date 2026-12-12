---
id: TASK-702
title: >-
  Arrange in Rust to the end: one row map, kernel overlays, and the Lua arrange
  render goes
status: Done
assignee: []
created_date: '2026-12-07T13:49:00Z'
updated_date: '2026-12-12T16:53:00Z'
labels:
  - agent:builder
milestone: m-23
dependencies: []
priority: high
ordinal: 970000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The painter (painter/body.rs declines a row open in place) and the key fast path (keymap/seats.rs Native: rows, parts, master, WindowTime, places from the hook paw.cursor.places) each keep their own idea of what a row shows. Lua sends the second one again each turn. Each operator moved to the kernel found one more rule that only Lua knew (the work on p x c: three review rounds for the block shift, the block edge, the time map of a subproject). Make one kernel-owned row map, built from the model and the view state (ViewRows of ADR 0140): for each row its part, its kind, the block and shift of a subproject open in place, its time map (song, own time of a subproject, folds), and its scope. The painter, the motions, the operators, the selection and the visual mode read it. The Lua hook paw.cursor.places and the copied fields of Native go. Design first: a proposed ADR, then the build.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A proposed ADR names the row map, its owner, its inputs and its readers; it amends 0140 and the decision on the native keys
- [ ] #2 Native keeps only what Lua alone can know (scopes, hint delay); rows, parts, master, time and places come from the row map
- [ ] #3 The painter draws a row of a subproject open in place (no Decline::InPlace); real keys x p P in two blocks with an own tempo give the same clips as the Lua path
- [ ] #4 bench: j and x no slower than main; a turn builds the row map only when the model, the scope or the folds changed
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
12-07 bundle: absorbs TASK-690 (kernel overlays), TASK-647 (the Lua arrange render and clip layers go) and TASK-691 (a harder parity test: dropped, golden screen tests in Rust replace the parity with Lua once the Lua render goes). Order: plan reviewed first, then row map, overlays, then the Lua render goes. TASK-663 (Rust end of a turn) follows this bundle.

12-07: plan approved (5 steps, 3 split in 3a and 3b; each step its own run and merge). Step 1 building. ADR 0151 proposed, accepted after 685 merges.

12-07: step 1 built (b4bfdc8): folds per window per seat, open rows for the instance, parts_of in Rust, facades. Under review.

12-07: step 1 review: merge; short round (is_folder, gone-nest row, folds by key, docs, foldlevel save test).

On main in merge ab8b2cefdde46 (2026-12-07), set Done by tools/board-sync.sh.

12-07: step 1 merged (ab8b2ce). Steps 2 to 5 remain; board-sync set Done by the merge subject, set back.

12-07: step 2 at 853eee0; time folds, block folds and fold levels move to step 3. In review.

12-07: step 2 merged (f9d314a). Step 3a building.

12-08: 3a part 1 at 6f4b091 (folds in the row map, Lua fold copies gone). Left: 3a-2 the kernel paints the window; 3a-3 overlays; then 3b, 4, 5.

12-08: 3a-1 merged (eea4fcf). 3a-2 building.

12-08: 3a-2 at 7d37493: the kernel paints windows of plain part rows and the master head; groups, closing lines, fold rows, time and block folds, rows in place and nested windows still decline. Decided: the kernel makes the highlight groups of the part colors (3a-3).

12-08: 3a-2 merged (4b3bb03). 3a-3 (kernel overlays) building.

12-08: step 3a-3 merged (6ac3e3f): overlays, playhead, hues, meter holds in the kernel. The screen test fix: the check starts at the frame after the option change. 3a-4 building: no whole Lua frame for a cursor move.

12-08: step 3a-4 merged (a885a6a): a cursor move draws a move frame; j 90.5 -> 8.2 M warm, w 17.3 -> 7.3 M. 3b building: the other row kinds.

12-12: step 5 started (the Lua arrange render goes, goldens of the kernel first) on branch task-702-lua-render-goes at ee3c617. Report TASK-702-step5.md.

12-12: step 5 merged (d1d33509 goldens of the kernel, 16 edge cases; 2b1f7a00 VCA head in the kernel; 11c46667 OtherHead decline). The Lua render stays (graphical scene 150 frames, snapshots 28, declines 40): ADR 0163 accepted. Owner 12-12: close m-23 without the follow-ups; the delete of the Lua render moved to TASK-772 (m-13) after 769, 770, 771. ACs: #1 ADR 0151 accepted; #2 and #4 met by steps 3a (j 90.5 -> 8.2 M); #3 golden cases in_place, in_place_own_tempo, in_place_gap.
<!-- SECTION:NOTES:END -->

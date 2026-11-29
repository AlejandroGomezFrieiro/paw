---
id: TASK-423
title: Piano roll lane host (PR3)
status: Done
assignee: []
created_date: '2026-11-29T11:39:00Z'
updated_date: '2026-11-29T21:36:00Z'
labels:
  - agent:builder
  - ux
  - bundle
milestone: m-15
dependencies:
  - TASK-422
  - TASK-450
priority: high
ordinal: 516000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Bundle PR3 of the piano roll design (backlog/docs/designs/piano-roll.md, part 18 "The lane host"; the owner approved the design and its recommendations on 2026-11-29). Bundle PR3. Milestone m-15. Label `agent:builder`. Size L. Read the design first: its golden screens are the targets, blessed in tests/roll_ux.lua with a real-key test beside each.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 `paw.editor.lanes`: a host of lanes under a time axis, with Teal records. `pianoroll_strip.tl` becomes the velocity lane and one kind of controller lane.
- [ ] #2 `\l` opens the lane picker: velocity, CC 0 to 127 by name and number, pitch bend, channel pressure, program, the takes lane.
- [ ] #3 `<C-w>j` `<C-w>k` move the focus. The keys of "A lane in focus" work, with the code of the curve editor (shared, not copied).
- [ ] #4 `gC` focuses or adds the lane, `<C-w>f` opens the lane in a window of its own.
- [ ] #5 The set of lanes and their heights are window state. A new window shows the lanes that the clip uses (Q5).
- [ ] #6 The velocity lane shows each note of a chord (P11): the bar of the note at the cursor is drawn in front, and `K` lists the chord.
- [ ] #7 The pointer keeps the menu on the lane name.
- [ ] #8 `tests/keys_constitution.lua` passes. Golden screen of two lanes with the focus in the second. A row in `bench/RESULTS.md` for a key with 8 lanes on 10 000 notes.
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
2026-11-29: a builder builds it on branch task-423-roll-lane-host, after PR2 merged.

2026-11-29: the builder reports the 8 criteria met with real-key tests; main merged after marks B. Speed: with 8 lanes on 10 000 notes, l in the velocity lane takes 31 ms and <C-w>j 19 ms on a dev build (bench budget 15 ms, key rule 100 ms); most of it is api.clip_get, called about 30 times a frame. ADR 0069 proposed (paw.editor.lanes). An opus review runs.

2026-11-29 review: sent back for one hard finding: with a controller lane in focus the grid gives song beats but the pitch rows give clip beats, so a visual region that crosses into a lane, and < and >, are wrong on a clip that does not start at beat 0. Also: a cheap fix of the speed (keep the clip per edit count), the focused lane always shows, the range in the velocity value, docs and ADR 0069 text. The same builder fixes.

2026-11-29: the fix round is in: every column in the roll is a clip beat, lanes too (tests on a clip at 16.3125); clip_get kept per edit count (Ctrl-w j 214 to 15 ms; l in the velocity lane 24 ms under load, over the 15 ms budget); the focused lane shows; v76-112; ADR 0069 has the window rule. A short opus review runs.

2026-11-29 review of the fix round: merge, no hard findings (the curve editor's origin is 0 outside the roll; the clip cache cannot go stale). Known gap: l in the velocity lane is 24 ms under load with 8 lanes on 10 000 notes, over the 15 ms bench budget, under the 100 ms key rule. Open: gc in a lane (no model of a muted controller); a roll selection does not highlight lane points, and :curve.generate in a lane ignores the region. Merge checks run.

On main in merge 608eef99 (2026-11-29), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

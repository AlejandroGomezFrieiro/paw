---
id: TASK-862
title: >-
  Time grammar core: the auto grid that follows the zoom, the way out of an
  editor, and the mark of the point
status: Done
assignee: []
created_date: '2026-12-16T11:18:00Z'
updated_date: '2026-12-18T04:24:00Z'
labels:
  - agent:builder
  - ux
  - keys
  - size-M
milestone: m-27
dependencies:
  - TASK-866
  - TASK-206.9
priority: high
ordinal: 1118000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Build the core bundle of the time grammar. Design: ADR 0188 and backlog/docs/designs doc-1 (changes C1 to C13) and doc-3 (changes R1 to R13). Scope: C1 to C5, C7 to C10b (the ladder of auto down to 1/4096 beat with the density D, z[ z] on auto, a fixed grid under one column doubles, auto by default in the arrange view, the roll keeps its note value; zw zW leave an editor, ]z [z (ADR 0191), the time crosses at open and at zw, the path in the window bar, the second Esc hint, <Space>ve, paw.opt.editor_open in place of roll_open, an editor at its own place follows the arrange clip), R1 (the point is the left edge of the cursor block: a bright edge, a mark in the ruler, exact times in the messages of S ma P \fi \fo), R4 (typed places after : such as :3.2.50, :+1/16, :+12ms), R6 (each motion moves the held edge in the grab mode of the piano roll), and the pages of C13 that these change. Ctrl-^ stays the alternate of Vim and no page teaches it as the way out.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Property test of paw.timegrid: at each zoom the auto cell is at least D columns; each line of a coarsened fixed grid is a line of the fixed grid; a key step is never under one column
- [x] #2 Lua tests with real keys: Enter, a move, zw gives the arrange cursor the tick of the editor; Enter opens at the arrange tick; a second Esc gives the hint
- [x] #3 Lua tests with real keys for the rule of the point: S, ma, P and \fi act at the left edge of the block at a coarse zoom, and the message gives the exact time
- [x] #4 Typed places: :3.2.50, :+1/16, :-2 and :+12ms move the cursor, and in the grab mode of the roll they move the held edge
- [x] #5 docs/reference grammar.md, key-rule.md, keys.md, piano-roll.md, windows.md, arrange-view.md and options.md tell it; Vale reports 0 alerts
- [x] #6 tests/keys_constitution.lua checks zw zW ]z [z in each editor; :lua =paw.keyrule.broken() lists nothing new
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
PO 2026-12-17: depends on U9 (206.9). Both change the keys, the grab stack and the start-up order of the runtime. Start after U9 merges.

12-18 review: sent back (drums and notation lack zw zW ]z [z; drums README teaches Ctrl-^; meter of coarsen; a test with no grid pin; grid bars cap; follow_arrange redraw; cost of grid builds). Decided: the point glyph ▿, the message at open, the path in the title at 80 columns, a fixed grid under one column doubles.

12-18 merged (1ac3c35). ADR 0213 accepted. Round 2 of review fixed: zw zW ]z [z in drums and notation (paw.editor.scope_keys), coarsen by the whole meter map, a test with no grid pin, grid bars <= 16. Speed: the first +21%/+14% were noise (second sample 0.89 and 0.78).
<!-- SECTION:NOTES:END -->

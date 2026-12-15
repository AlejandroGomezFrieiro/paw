---
id: TASK-762
title: Use one rule for piano roll motions and operator ranges
status: Done
assignee: []
created_date: '2026-12-11T21:28:00Z'
updated_date: '2026-12-15T08:05:00Z'
labels:
  - agent:builder
  - terminal-first
  - editing
milestone: m-25
dependencies:
  - TASK-760
references:
  - crates/paw-core/src/keymap/roll.rs
  - runtime/lua/paw/views/pianoroll.tl
  - tests/kernel_calls.lua
  - architecture/decisions/0133-the-kernel-takes-a-key-when-lua-says-it-can.md
  - >-
    architecture/decisions/0153-the-piano-roll-in-the-kernel-by-the-model-of-the-row-map.md
priority: high
ordinal: 600
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Start with the duplicated row, pitch and time motions. Make the kernel calculate the destination and range once for both paths. Keep mappings, custom grids and extension policy in Teal. Do not move every key to Rust.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Inventory the duplicate decisions. Remove the second calculation for built in beat grids. A Lua command and a direct key call the same calculation. Keep the documented fallback for seconds and frames.
- [x] #2 Compare h j k l, counts, folded pitches, visual ranges, a remapped operator and Esc at both edges. Check cursor, sound preview, events, registers, dot and one undo per edit.
- [x] #3 Keep native movement free of Lua calls. Report both paths against the key baseline and list the next duplicate by measured cost or demonstrated divergence.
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
Merged (a2fd147). One move rule in the kernel (RollStep); keys and Lua commands call it through paw.api.roll_move; Lua walks only seconds and frames. Lua operators in the roll get the region of keymap::aim. Fix: paw.roll_clips.add wrote the list of edited clips in place. tests/kernel_calls.lua runs 18 motion rows and 10 operator rows through both paths. Native j and l make no Lua call; gsj takes one turn (22.6 M against 24.0 M, dev build). ADR 0177 accepted.
<!-- SECTION:NOTES:END -->

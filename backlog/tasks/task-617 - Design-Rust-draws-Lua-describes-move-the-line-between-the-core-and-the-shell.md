---
id: TASK-617
title: >-
  Design: Rust draws, Lua describes (move the line between the core and the
  shell)
status: Done
assignee: []
created_date: '2026-12-02T18:04:00Z'
updated_date: '2026-12-06T09:42:00Z'
labels:
  - agent:builder
  - design
milestone: m-23
dependencies: []
priority: high
ordinal: 885000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Owner 2026-12-02: move the line between Rust and Lua to the correct place. Today the views, layout, text buffers, keymaps and Ex parsing are in Teal (about 147k lines in runtime/), and Lua builds the cells of each frame through paw.api calls. A cursor move costs 17 to 24 M instructions and 7 to 12 ms, j allocates 832 kB of Lua, dd 5.1 MB, Enter on a clip 370 to 540 ms, a playing frame 2.3 M instructions. Neovim's split: the core owns buffers, windows, layout and redraw; Lua configures and reacts. Target: Rust owns the frame (layout, windows, text buffers, the standard views, dispatch of built-in actions); Lua configures, describes views declaratively for Rust to draw, adds layers and actions, and reacts to events. Generalizes ADR 0120 (m-23 R1 to R7 view by view) and evaluates Luau against LuaJIT+Teal in the same decision.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Measured diagnosis of where each key and frame spends instructions and allocations, by layer (keymap, action, view, layout, scene, diff), on the large project
- [ ] #2 Proposed ADR(s): the new line, the declarative view contract for Lua and extensions, what stays in Lua, and the text changes to AGENTS.md philosophy points 2 and 8 and to ADR 0120/0121
- [ ] #3 A prototype of the arrange view drawn by Rust, measured against the targets: a move under 1 M instructions with zero Lua allocation, a clip opens under 20 ms, a playing frame under 0.3 M instructions
- [ ] #4 A Luau trial: one runtime module and the extension API under Luau through mlua, with the cost of the type check and of the VM measured against LuaJIT+Teal, and a recommendation
- [ ] #5 A migration plan as tickets for one agent each, in order, with the tests that guard each target (counts, not time), and which existing tickets it absorbs (m-23, m-22 seam, 615 T1/T2)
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
Owner 12-02: agrees with the direction (do most things in Rust): yes to ADR 0127, ADR 0128, the AGENTS.md text of points 2 and 8, and no compatibility layer for Lua-drawn views. Next: an independent opus review of 0127/0128 before acceptance and any build (budget: next week).

12-06 review round 1 done. ADRs 0127 and 0128 accepted. Plan tickets: D0 636, D1a 637, D1b 638, D1c 639, D2a 640, D2b 641, D2c 642, D3a 643, D3b 644, D4a 645, D4b 646, D4c 647, D5 648, D6 649, D7 650, D8 651, D9 652, D10 653, D11 654; chord analysis 634. Only branch task-617b-bench-layers (f2782d45) merges; the prototype stays on its branch for 646.

12-06: Done. Design, ADRs 0127 and 0128 (accepted), plan tickets TASK-636 to TASK-654; bench layers merged (part of batch 2641687). The prototype stays on branch task-617-rust-draws-lua-describes for TASK-646.
<!-- SECTION:NOTES:END -->

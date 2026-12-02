---
id: TASK-586
title: 'Rust owns data and hot paths: measure, then the ADR and the plan'
status: Done
assignee: []
created_date: '2026-12-02T06:36:00Z'
updated_date: '2026-12-02T07:06:00Z'
labels:
  - agent:builder
  - architecture
  - perf
milestone: m-23
dependencies: []
priority: high
ordinal: 854000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Owner 2026-12-02: move the priority to 'Rust owns data and hot paths; Teal is the shell'. paw has about 193k lines of Rust and 370k of Lua and Teal (148k Teal runtime, 35k Lua runtime, 102k extensions, 70k tests). Data-heavy work in Lua costs memory (tables) and garbage, and the two-language core costs a seam (ADR 0118, m-22). This ticket gives the facts and the design; the moves are the next tickets.
1. Measure on the large project of bench/profile (187x56), each key of the profile scenario keys and the help, search, open and playback paths: the time of the kernel thread split into Rust, compiled Lua, interpreter, garbage collector and trace compiler (drive.py --luaprof and --record, bench/profile.md), the GC cycles and Lua heap per key, and the Lua heap by owner after a start with the large project (model mirrors, view data, indexes, caches). Load-independent counters first (instructions, bytes, GC cycles).
2. Rank the areas of runtime/lua and extensions by what a move to Rust saves (time per key, memory, seam surface) and what it costs (lines, API change, tests).
3. A proposed ADR: what Rust owns (the model and every derived index, search, data of views, heavy engines), what Teal keeps (keys, commands, the composition of views, config, extensions), the boundary rules (typed values from Rust per ADR 0118, no Lua mirror of model data, views ask Rust for their rows), how extensions keep working, and how this relates to m-11 (notation and utau in Rust), m-22 (the seam) and TASK-583 (lazy loading, m-18).
4. The plan: an ordered list of bundles, each with its scope, the measure it must move and its size, for the orchestrator to make tickets.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Measures per key and per area, with Rust, Lua and GC split, in bench/RESULTS.md and the profile files
- [ ] #2 A ranked table of areas with saving and cost
- [ ] #3 A proposed ADR in the report part 1, by the architecture skill
- [ ] #4 An ordered list of bundles in the report part 1, each with scope, measure and size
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
2026-12-02: builder spawned (owner: priority over lazy loading and the memory/CPU follow-ups).

2026-12-02: reported (adfc740, 3d4fba4, bc7fcca, 94e825a): probes --counters, --alloc, heap census; on keys paw-core Rust is about 3 % of the kernel thread, the seam 25-30 %, LuaJIT GC 18-23 %, strings and allocator 10-13 %, Lua 27-35 %; heap after start 36.8 MB, 23.9 MB of it chord analysis; <leader>fg keeps a 31 MB index. ADR 0120 accepted. Bundles TASK-587..TASK-593.

On main in merge 03e9212dccd5d (2026-12-02), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

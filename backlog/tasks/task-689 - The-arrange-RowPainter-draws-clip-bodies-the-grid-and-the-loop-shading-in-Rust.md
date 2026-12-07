---
id: TASK-689
title: >-
  The arrange RowPainter draws clip bodies, the grid and the loop shading in
  Rust
status: Done
assignee: []
created_date: '2026-12-07T05:27:00Z'
updated_date: '2026-12-07T13:39:00Z'
labels:
  - agent:builder
milestone: m-23
dependencies:
  - TASK-646
ordinal: 957000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Port roles/arrange.tl, roles/notes.lua, clip_looks.tl, the grid and the loop shading to the RowPainter. Exact parity with Lua; golden screens unchanged.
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
12-07: built (46843f0, d365692); report in; under review.

12-07 review: sent back once (ported paths with no Lua comparison: db waves, half blocks, takes, link/offline, warps, badges, meter/tempo grid; stamp inputs chosen/cursor/linked unguarded; one canvas; offline flag in stamp).

12-07: review round done (fa90f9b): every ported path compared with Lua or declined; stamp inputs tested one at a time; ADR 0146 proposed (amends 0140). Merging.

On main in merge 7648796bb5fb6 (2026-12-07), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

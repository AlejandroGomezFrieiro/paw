---
id: TASK-723
title: >-
  The keys that still call Lua run in the kernel, with no whole Lua frame after
  them
status: Done
assignee: []
created_date: '2026-12-08T18:34:00Z'
updated_date: '2026-12-09T06:04:00Z'
labels:
  - agent:builder
milestone: m-23
dependencies: []
ordinal: 991000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the JIT audit. The interpreter share of the Lua that stays on hot keys is 44 to 51 percent, and local fixes cannot bring it down: the cost is the Lua key handler and the whole Lua frame after it (key=1, render_view=1), 16 to 80 M instructions per key. Keys that still call Lua, in both the arrange view and the piano roll: u, v, V, P, r, A, i, o and the keys of visual mode. In the piano roll also: dd, cw, p, +, -, [, ], ~ and Ctrl-a (check each against main first: some may have moved since the audit). Move each into the kernel, or give it a kernel frame. The evidence is the section '2026-12-08: the interpreter share of the Lua that stays on the hot keys' of bench/RESULTS.md, with the scenario drive.py hot.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Each listed key gives 0 key calls and 0 whole Lua frames in drive.py hot, or the report names why it stays Lua
- [ ] #2 Parity rows with real keys for each key that moves (tests/kernel_calls.lua)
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
12-09: merged (undo, redo and the note value keys in the kernel, ADR 0155). Follow-ups: visual operators (TASK-741), a kernel frame after an edit (TASK-742); the roll frame is TASK-650 step 6.
<!-- SECTION:NOTES:END -->

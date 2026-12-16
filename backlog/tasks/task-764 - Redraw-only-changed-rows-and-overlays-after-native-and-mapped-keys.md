---
id: TASK-764
title: Redraw only changed rows and overlays after native and mapped keys
status: In Progress
assignee: []
created_date: '2026-12-11T21:28:00Z'
updated_date: '2026-12-15T22:27:00Z'
labels:
  - agent:builder
  - terminal-first
  - performance
milestone: m-25
dependencies:
  - TASK-760
  - TASK-650
  - TASK-702
  - TASK-706
references:
  - architecture/decisions/0140-kernel-painter-kept-looks.md
  - architecture/decisions/0119-terminal-writer-thread-newest-frame-wins.md
  - tests/kernel_calls.lua
priority: medium
ordinal: 825
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Build on the current arrange, ruler and roll painters, not another renderer. Trace which edits still rebuild a frame. Fix the largest costs first.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Count work for cursor, selection, rename, note velocity, playback and a one row scroll. Unaffected rows and rulers are reused for built in keys and equivalent Lua mappings. Include extension heads.
- [ ] #2 Compare incremental output and hit regions to a full frame after each step, resize, theme change, split, fold and undo. Unknown extension changes must never leave stale cells.
- [ ] #3 On the reference song reach p95 below 16 ms for motion and 50 ms for edits from key to terminal output. Report visible latency separately. Verify a slow reader gets the newest state without blocking keys.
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
12-15 PO: start after TASK-832 and TASK-825 are on main. 832 and 764 both change the cells that a frame compares; 825 gives the byte baseline.

Finding from 825: a j frame is about 480 bytes, two runs of about 37 columns (the row left and the row entered). The terminal writer already compares frames, so the 544 cells are a count before the compare. Redrawing only changed rows saves kernel and compare work, not bytes: judge 764 by instructions, not bytes.
<!-- SECTION:NOTES:END -->

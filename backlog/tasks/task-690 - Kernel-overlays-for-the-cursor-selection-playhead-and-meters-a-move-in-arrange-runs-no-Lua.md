---
id: TASK-690
title: >-
  Kernel overlays for the cursor, selection, playhead and meters; a move in
  arrange runs no Lua
status: Done
assignee: []
created_date: '2026-12-07T05:27:00Z'
updated_date: '2026-12-07T13:51:00Z'
labels:
  - agent:builder
milestone: m-23
dependencies:
  - TASK-646
ordinal: 958000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Remove the hybrid looks (painter_keep and friends), draw the cursor, selection, playhead and meters as kernel overlays, and a Rust status position component. Guard: T.input of jkwbGgg gives 0 key, 0 render and 0 render_live calls. Bench: no key slower than main.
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
12-07: absorbed by TASK-702 (one bundle: arrange in Rust to the end).
<!-- SECTION:NOTES:END -->

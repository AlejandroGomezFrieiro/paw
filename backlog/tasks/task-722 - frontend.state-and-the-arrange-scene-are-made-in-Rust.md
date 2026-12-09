---
id: TASK-722
title: frontend.state and the arrange scene are made in Rust
status: Done
assignee: []
created_date: '2026-12-08T18:19:00Z'
updated_date: '2026-12-09T14:45:00Z'
labels:
  - agent:builder
milestone: m-23
dependencies: []
ordinal: 990000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The rest of D3d (ADR 0127 section 4), after TASK-663. TASK-663 calls Lua at the end of a turn only when Lua has work. But while a connection watches the screen (frontend.watch, scene.watch), a turn that asks a redraw still runs the Lua part, because Lua builds frontend.state and the scenes of the views. Build frontend.state, and the scene of each view that the kernel draws, in Rust, so that a watched move calls no Lua.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 With a connection that watches frontend.state, j k w b in the arrange view give 0 close_turn (kernel call count, real keys)
- [ ] #2 The state and the scene that a connection gets are the same as before (a parity test against the Lua build)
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
On main in merge d7bac14dd9b9d7 (2026-12-09), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

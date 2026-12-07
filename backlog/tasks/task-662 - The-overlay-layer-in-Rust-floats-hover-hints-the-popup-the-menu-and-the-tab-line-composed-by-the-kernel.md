---
id: TASK-662
title: >-
  The overlay layer in Rust: floats, hover, hints, the popup, the menu and the
  tab line composed by the kernel
status: Done
assignee: []
created_date: '2026-12-06T14:01:00Z'
updated_date: '2026-12-07T06:13:00Z'
labels:
  - agent:builder
milestone: m-23
dependencies:
  - TASK-644
priority: high
ordinal: 930000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
D3c of ADR 0127. Part 1 of D3b (TASK-644) moved the layout and the composition of the windows to the kernel. The floats, the hover, the hints, the popup, the menu and the tab line are still drawn in Lua over the whole frame. Move their composition to the kernel, so that a key in a float does not redraw the windows under it.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 With a float open over three windows, one key in the float gives 0 render_view calls for the windows under it (a guard in tests/frames.lua)
- [ ] #2 The golden screens are the same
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
On main in merge b2eeea521be16 (2026-12-07), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

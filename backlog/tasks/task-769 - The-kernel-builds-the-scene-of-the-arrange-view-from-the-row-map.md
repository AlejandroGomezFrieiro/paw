---
id: TASK-769
title: The kernel builds the scene of the arrange view from the row map
status: To Do
assignee: []
created_date: '2026-12-12T16:35:00Z'
labels:
  - agent:builder
milestone: m-13
dependencies: []
references:
  - architecture/decisions/0163-arrange-scene-before-lua-render-goes.md
priority: medium
ordinal: 1024000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
ADR 0163 condition 1, ADR 0127 target: the kernel emits the role nodes of an arrange window (clip, beats, curve, hmeter, switch, playhead, parthead, label, button, knob) from the row map, so the graphical window needs no Lua render. Start when the window is resumed.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The scene of each golden case of the kernel equals the scene of the Lua render (a parity table), and a scene frame calls Lua 0 times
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

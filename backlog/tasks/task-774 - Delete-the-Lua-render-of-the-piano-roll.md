---
id: TASK-774
title: Delete the Lua render of the piano roll
status: To Do
assignee: []
created_date: '2026-12-12T19:16:00Z'
labels:
  - agent:builder
milestone: m-13
dependencies: []
references:
  - architecture/decisions/0163-arrange-scene-before-lua-render-goes.md
  - >-
    architecture/decisions/0153-the-piano-roll-in-the-kernel-by-the-model-of-the-row-map.md
priority: medium
ordinal: 1029000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Step 7 of the plan of TASK-650 (moved to m-13 on 12-12, as the arrange delete TASK-772 by ADR 0163): view:render of the roll, roll_draw.tl (about 2 370 lines) and the drawing parts of pianoroll_stack, _takes, _strip and _lanes go; golden screens of the kernel replace tests/screens/roll_note, roll_takes and roll_ux. The scene of the graphical window still needs the Lua render, so this waits for the kernel to build the scene of the roll, as TASK-769 does for the arrange view.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 rg 'view:render' runtime/lua/paw/views/pianoroll* is empty; golden screens of the kernel and the full suite pass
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

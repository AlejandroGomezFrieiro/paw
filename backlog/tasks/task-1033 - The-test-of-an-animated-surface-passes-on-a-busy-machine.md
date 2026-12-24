---
id: TASK-1033
title: The test of an animated surface passes on a busy machine
status: To Do
assignee: []
created_date: '2026-12-24T12:37:00Z'
labels:
  - agent:worker
milestone: m-24
dependencies: []
priority: medium
ordinal: 1305000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Failed one time in a complete Lua suite (2026-12-24, load about 37), then passed in the next complete suite and 20 times alone. tests/surfaces.lua, 'an animated surface draws its layer, and a window of it under a float gets no call': the first row gave { true, false, number } and not { true, true, number }. So the animation got its calls, and the screen did not show the line. The clock of the budget is a fake in this test, so the budget of the frame is not the obvious cause. The error output of the same part has 'the Lua heap is full, over the 39 MiB of paw.opt.lua_memory'; it is not known if another test of the file writes that on purpose. The cause is not found.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The cause is named, with a way to make the test fail each time on the old code
- [ ] #2 The cause is fixed in paw or in the test, with no retry and no wider limit
- [ ] #3 The part passes 20 repeats while the machine is busy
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

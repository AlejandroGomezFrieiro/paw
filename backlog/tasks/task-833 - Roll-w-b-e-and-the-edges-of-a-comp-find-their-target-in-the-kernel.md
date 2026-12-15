---
id: TASK-833
title: 'Roll: w, b, e and the edges of a comp find their target in the kernel'
status: To Do
assignee: []
created_date: '2026-12-15T08:05:00Z'
labels:
  - agent:builder
  - performance
milestone: m-18
dependencies: []
priority: low
ordinal: 1088000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The last motions of the roll in normal mode whose target is in Lua (note_motion, to_note). Each costs a Lua key turn, about 22 M instructions against 17 M for l in the kernel (dev build). to_note mixes a reset of the pitch with set_tick.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 w, b, e and the edges of a comp make no Lua call (tests/kernel_calls.lua)
- [ ] #2 The Lua command and the key give the same cursor for each motion on one fixture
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

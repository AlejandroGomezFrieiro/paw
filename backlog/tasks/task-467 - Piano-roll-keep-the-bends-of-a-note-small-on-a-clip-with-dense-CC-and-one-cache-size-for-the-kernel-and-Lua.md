---
id: TASK-467
title: >-
  Piano roll: keep the bends of a note small on a clip with dense CC, and one
  cache size for the kernel and Lua
status: To Do
assignee: []
created_date: '2026-11-30T09:34:00Z'
labels:
  - agent:worker
  - follow-up
milestone: m-15
dependencies: []
ordinal: 731000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Follow-up of TASK-462. roll_draw.tl bend_in and pianoroll.tl note_data.own now scan every move inside the span of each drawn note, not only the bends with a key; on a clip with dense CC (CC1 each 1/64 beat) the cost of a frame can go up. Keep a subset of own bends in paw.clip_moves and bench a dense-CC row. clip_moves.tl keeps 64 clips and the kernel 16: align them or write the relation. view:change calls note_at twice. The kernel's carry finds the owners of all moves twice for each edit (about 3 ms on 27 500 moves).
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

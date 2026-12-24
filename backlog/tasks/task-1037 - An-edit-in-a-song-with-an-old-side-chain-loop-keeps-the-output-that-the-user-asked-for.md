---
id: TASK-1037
title: >-
  An edit in a song with an old side-chain loop keeps the output that the user
  asked for
status: To Do
assignee: []
created_date: '2026-12-24T21:10:00Z'
labels:
  - agent:builder
milestone: m-18
dependencies: []
priority: low
ordinal: 1309000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the second review of the loops of routes (2026-12-24). Only for a song from an older paw that has a loop through a side-chain; the sound changes, with a message, and u takes it back. (1) :group of a part of that loop into a new subgroup moves its output to the master; main keeps it in the subgroup. (2) A part that the user takes out of the group and puts back, or whose other target is deleted, plays past the group; main gives the old route. In both, the loop is the one that was there before (is_new_loop in crates/paw-model/src/document/loops.rs). (3) is_new_loop computes the loops again at each call: one edit in a song of 300 parts with an old loop costs about 7 ms, main under 1 ms.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Cases 1 and 2 keep the route of main, or ADR 0283 says why not
- [ ] #2 One edit computes the loops of the project at most two times, counted in a test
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

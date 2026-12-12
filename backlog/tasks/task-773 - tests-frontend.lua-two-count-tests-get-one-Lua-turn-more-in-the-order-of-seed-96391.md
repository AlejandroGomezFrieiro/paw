---
id: TASK-773
title: >-
  tests/frontend.lua: two count tests get one Lua turn more in the order of seed
  96391
status: Done
assignee: []
created_date: '2026-12-12T18:17:00Z'
updated_date: '2026-12-12T19:09:00Z'
labels:
  - agent:worker
  - m-24
milestone: m-24
dependencies: []
priority: high
ordinal: 1028000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found by the batch gate on 12-12. With tests/tools/suite.sh -j 2 --shuffle 96391 (full suite), tests/frontend.lua fails: 'a move after a connection stopped to watch the state calls no Lua' (j after the unwatch: close_turn 1, want 0) and 'an option that two caches read stays heard until the last of them forgets it' (no reader left: 1, want 0). It fails the same at 7d544333 (before the merges of 12-12), so it is older. It passes alone and in other orders: a test before them in the same paw pass leaves a watcher, a request of a frame or another state that costs one Lua turn. In the failing run the tests before the first failure were 'the frontend is told colours, chains, both meter sides and when notes change' and 'a picker in a floating window takes clicks and the wheel'.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Find the test that leaves the state, and fix the cause (the leak in the runtime or the cleanup of the test), not the count
- [ ] #2 tests/tools/suite.sh -j 2 --shuffle 96391 passes, and so do 3 other seeds
- [ ] #3 The leak check of the part (T.last 'leaves no state behind') finds this kind of state, if that is cheap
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
12-12 merged (21d4b61, e744d9c): the runner forgets the frontend's option reads and draws at the terminal size after a snapshot of another size. Seeds 96391, 11, 4242, 777 pass. AC #3 not done: neither leak is visible without new runtime API.
<!-- SECTION:NOTES:END -->

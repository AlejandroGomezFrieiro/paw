---
id: TASK-712
title: Two live frame tests of the arrange view call Lua under load
status: Done
assignee: []
created_date: '2026-12-08T06:24:00Z'
updated_date: '2026-12-08T13:10:00Z'
labels:
  - agent:worker
milestone: m-24
dependencies: []
priority: high
ordinal: 980000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Seen 12-08 in a full suite under load (shuffle 11, -j 4 on 4 cores) in a branch that touches only tests/attr.lua and tests/live_limits.lua. tests/frames.lua failed 'the kernel moves the playhead and the meters of a window of the arrange view with no call of Lua' and 'while the song plays, the frames of a screen that the kernel draws call no Lua'. Both pass alone and with the same seed under only. The output of the failure was not kept. Find what under load makes a whole Lua frame or a Lua call in a live frame: a wall-clock condition in the test (TEST-LESSONS rule 4) or a real race in the kernel's live frames. Quarantined the same day.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The cause is named, with the failing output
- [x] #2 Both tests pass 50 runs shuffled on 4 cores under load; the quarantine lines are removed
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
12-08: cause: test order, not load (seeds 1, 2, 11 failed with no load). (1) A half-typed key of an earlier test left the key-hint timer, which fired in the 30 measured frames; still_screen() now steps the manual clock past it. (2) Kernel bug: after the tab line was hidden, the kernel still asked Lua for its sections in each live frame; Bars::due(now, tabs_shown) fixes it, with a Rust test (mutation fails). 100 runs shuffled on 4 cores under load: no frames failure. Quarantine lines removed.

On main in merge 1707e670b1e56 (2026-12-08), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

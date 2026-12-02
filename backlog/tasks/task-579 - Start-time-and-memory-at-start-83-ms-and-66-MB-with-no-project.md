---
id: TASK-579
title: 'Start time and memory at start: 83 ms and 66 MB with no project'
status: Done
assignee: []
created_date: '2026-12-02T05:20:00Z'
updated_date: '2026-12-02T06:54:00Z'
labels:
  - agent:builder
  - bench
  - perf
milestone: m-6
dependencies: []
priority: high
ordinal: 847000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
bench of 2026-12-01 (TASK-576 branch, bench/RESULTS.md): first frame with no project 83 ms (35 ms in the profile of 2026-11-21, 43 ms startup.sh on 2026-11-19), large project 156 ms (113 ms). Resident memory after the start 66 MB with no project, 111 MB with the large project (88 MB). The daws harness reports 224 MB while the demo song plays in the terminal (DAWS.md says 38 MB on 2026-11-19). Already in f937d89, not from the cleanup of 2026-12-01. Find the commits (bisect with bench/build.sh builds and bench/profile startup or bench/startup.sh), and fix what can be fixed.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The commits that added the start time and the memory are named, with numbers
- [ ] #2 Start with no project and memory at start are back near the 2026-11-21 level, or the report names what is left and why it is needed
- [ ] #3 The 224 MB while playing in the daws harness is explained or fixed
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
2026-12-02: builder spawned (owner: fix the regressions of the bench of 2026-12-01).

2026-12-02: reported on branch task-579-start-time-memory (7df9afa, 4a6a5ed, 2238bab, d4dcbb5, cc0a586). Causes: paw.ext.caller walked the stack at each registry put before any extension loaded (170 M of 525 M instructions, about 10 MB); 268ad37 made Engine::new write 8 192 device slots (+4.3 MB at each start and offline render); mimalloc +2.3 MB (kept); 120 more modules at start (88 M instructions); the 224 MB of the daws harness is the help index of the whole manual when paw runs in the checkout. Empty start 501 M to 340 M instructions, first frame 84 to 58 ms, RSS 67.3 to 54.9 MB. Follow-ups: help index memory, lazy views and commands, daws harness folder. In review.

2026-12-02: review merge with fixes; sent back for the audio thread growth of the device table (page faults on the audio thread: a small slot with the large part boxed by the main thread instead), the doc comment of paw.ext.caller, icount.py on aarch64.

2026-12-02: review fixes 1680648 (loudness window boxed on the main thread and sent with the device, freed through the garbage queue; Engine::new writes the whole table again, a slot is 80 bytes, the table 0.6 MB), cc0a586 (doc of paw.ext.caller), icount.py by platform; ff5651c numbers: empty start anonymous 33.6 to 21.6 MB, resident 67 to 55.5 MB. Spot-checked; merge after TASK-580.

On main in merge e9d9e883aa4f5 (2026-12-02), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

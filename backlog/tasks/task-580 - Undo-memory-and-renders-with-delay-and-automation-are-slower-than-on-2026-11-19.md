---
id: TASK-580
title: >-
  Undo memory and renders with delay and automation are slower than on
  2026-11-19
status: Done
assignee: []
created_date: '2026-12-02T05:20:00Z'
updated_date: '2026-12-02T06:47:00Z'
labels:
  - agent:builder
  - bench
  - perf
milestone: m-6
dependencies: []
priority: high
ordinal: 848000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
bench of 2026-12-01 (TASK-576 branch, bench/RESULTS.md): memory after 1 000 undo steps 118 MB for 100 parts (44 MB on 2026-11-19) and 263 MB for 500 parts (94 MB). Renders with delay and automation on one thread: 100 parts 2 532 ms (1 860), 500 parts 12 292 ms (9 825); the plain audio and synth renders got faster. The churn loop of bench/memory.lua rises from 120 to 228 MB in its first half. Already in f937d89. Find the commits (bisect with bench/build.sh builds and bench/memory.lua, bench/render.lua), and fix.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The commits that added the undo memory and the render time are named, with numbers
- [ ] #2 Undo memory and the delay and automation renders are back near the 2026-11-19 level, or the report names what is left and why
- [ ] #3 A test or bench guards the fix where a test can (for example a bound on the memory of an undo step)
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

2026-12-02: reported on branch task-580-undo-memory-render (e68c084, HEAD 73a7f3e). Render: no regression; the 2026-11-19 one-thread column of results/final.jsonl (43aad5d) ran on every core (render.lua threads = info.threads or 1); one-thread instructions 646acbf 55.6 G, main 57.2 G. Memory: mimalloc (2e7374c) writes zeros on reused memory for the 2 MB delay lines; long delay lines now come from a mapping of their own. 500 parts after 1000 undo steps 227-301 to 161 MB; 100 parts 109-117 to 97-98 MB; churn 193-205 to 102-105 MB. In review (real-time page faults).

2026-12-02: review sent back: DelayLine::clear fills the whole mapped line on the audio thread (a block of page faults, and the line becomes resident); the every-core claim of the 2026-11-19 render is wrong (render.rs at 43aad5d gives pass.threads; 9 825 ms was one thread); soft fixes.

2026-12-02: review fixes a675e47 (DelayLine filled count, clear writes only pushed places; host ring cleared only when written; mincore test), merge of main 1fe077f. Render: one-thread wall times in turns, 100 audio parts with delay and automation: 43aad5d 5 476, 646acbf 3 325, main 3 451 ms (main 4 to 5 % slower than 646acbf); the 1 860 ms of final.jsonl is not reproduced, named open. Follow-up: a delay line sized from the longest time its parameters allow.

On main in merge 517e3b99eea53 (2026-12-02), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

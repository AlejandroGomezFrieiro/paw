---
id: TASK-872
title: 'Crash: the JIT profiler test ends with SIGSEGV now and then'
status: Done
assignee: []
created_date: '2026-12-17T00:18:00Z'
updated_date: '2026-12-17T02:59:00Z'
labels:
  - agent:builder
  - bug
  - crash
  - flake
milestone: m-24
dependencies: []
priority: high
ordinal: 1143000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
crates/paw-core/src/jit_profile.rs test the_profiler_starts_and_stops_many_times_while_other_threads_run aborted with signal 11 (SIGSEGV) in the flake check of an unrelated branch on 2026-12-17 (nextest, paw-core, test 493/1647, 0.46 s). It passed in about ten flake checks the day before. The last change of the file is c9f59c8 (the profiler keeps its SIGPROF on the Lua thread). A segfault is a bug of paw, not of the test: a profiler start or stop while other threads run can crash paw for a user too. Find the cause (signal delivery to a thread that is not the Lua thread, a handler that runs after stop, the LuaJIT profiler API called from the wrong thread, a race between start and stop) and fix it in the code. Reproduce first: run the test many times under load (for example cargo nextest run -p paw-core -E 'test(/the_profiler_starts_and_stops/)' with a stress loop or --test-threads and a busy machine), and give the rate before and after.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The cause is named with evidence (a backtrace or a reproduction), and the fix is in paw, not a skip or a retry of the test
- [x] #2 The test passes some hundreds of runs under load after the fix, and the report gives the counts before and after
- [x] #3 No other test of the profiler is weakened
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
Reviewed: cause from three core dumps (a SIGPROF in the gap between LuaJIT's sigaction and the relay's ran profile_signal on a busy thread; the Lua thread then stopped the profiler and set ps->g to null). Fix: start with a timer that does not expire, arm the real interval after the relay is back. 8/2200 crashes before, 0/2500 after. ADR 0200 accepted, 0160 amended.

Merged.
<!-- SECTION:NOTES:END -->

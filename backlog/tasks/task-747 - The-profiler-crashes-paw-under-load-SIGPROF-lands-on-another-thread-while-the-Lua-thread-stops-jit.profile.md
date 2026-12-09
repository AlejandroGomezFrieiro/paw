---
id: TASK-747
title: >-
  The profiler crashes paw under load: SIGPROF lands on another thread while the
  Lua thread stops jit.profile
status: Done
assignee: []
created_date: '2026-12-09T16:50:00Z'
updated_date: '2026-12-09T20:21:00Z'
labels:
  - agent:builder
  - m-24
milestone: m-24
dependencies: []
priority: high
ordinal: 1015000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
tests/startuptime.lua ('the profiler runs') crashed paw with SIGSEGV in LuaJIT profile_trigger (lj_profile.c:172, g->hookmask) in the merge checks of TASK-726, and the same SIGABRT+SIGSEGV pair showed in a release build of a flake check (12-09 18:42). LuaJIT on POSIX uses ITIMER_PROF + SIGPROF with no lock (profile_lock is a no-op). The kernel delivers SIGPROF to any thread of the process; paw has many threads. A handler on another thread races the Lua thread's profile stop (ps->g cleared) and touches g->hookmask with no lock. Users hit it too with :profile. Root-cause fix (design by the orchestrator, the builder may improve it): paw installs a permanent SIGPROF handler W at start, before any thread. After jit.profile starts (LuaJIT saves W as oldsa and installs its own handler L), paw re-installs W and keeps L in an atomic. W: on the Lua thread call L; on another thread pthread_kill(lua thread, SIGPROF); with no L, ignore. Before jit.profile stops, paw clears L. The handler is async-signal-safe.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A test that runs the profiler while other threads of paw are busy (a stress loop: start, stop, many times, with load from threads) passes 200 runs in a row under the suite; without the fix it crashes (show the failure rate before)
- [x] #2 SIGPROF never reaches LuaJIT's handler on a thread other than the Lua thread (a Rust test of W with a fake L counts the thread of each call)
- [x] #3 A SIGPROF after the stop does not kill paw (default action) and is not forwarded
- [x] #4 :profile start, stop, and the folded-stack file still work (tests/startuptime.lua and the profile tests)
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
Stress test: without the relay 100 of 100 runs failed (about 68 SIGSEGV, 32 killed by a late SIGPROF); with it 200 of 200 passed, two times. Review: MERGE, no hard finding; soft findings in TASK-748. ADR 0160 accepted.

On main in merge a06dfc83b879ed (2026-12-09), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

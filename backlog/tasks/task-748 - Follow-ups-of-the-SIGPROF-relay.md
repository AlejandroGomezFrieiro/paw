---
id: TASK-748
title: Follow-ups of the SIGPROF relay
status: To Do
assignee: []
created_date: '2026-12-09T18:27:00Z'
labels:
  - agent:worker
  - m-18
milestone: m-18
dependencies: []
ordinal: 1016000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Soft findings of the review of the SIGPROF relay of the profiler (crates/paw-core/src/jit_profile.rs): 1) Kernel::drop clears the kept handler of LuaJIT only on the owner thread; a kernel that profiles and drops on another thread keeps a stale handler, and lua_close then clears ps->g -> a null read on the next SIGPROF. Clear it in Drop with no owner check. 2) The owner is a raw tid: a tid reused after the owner thread ends could run the handler on a wrong thread. 3) Blocked::take in the tests uses sigpending, which includes process-directed signals; under plain cargo test (threads in one process) the stress test could disturb it. 4) The relay on macOS and the other Unix systems, if paw builds there. 5) A short window at the start where LuaJIT's handler is installed before the relay installs itself again (hookmask race only).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Drop of a kernel that profiles, on a thread that is not the owner, leaves no handler kept (a test)
- [ ] #2 The tests of the relay pass under plain cargo test as well as under nextest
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

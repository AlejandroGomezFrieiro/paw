---
id: TASK-622
title: paw lang is a tool process for user Teal
status: Done
assignee: []
created_date: '2026-12-02T19:09:00Z'
updated_date: '2026-12-15T17:32:00Z'
labels:
  - agent:builder
milestone: m-24
dependencies:
  - TASK-617
  - TASK-621
priority: medium
ordinal: 890000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
ADR 0125 points 2 and 4 (TASK-615): paw lang compile|check, a bare LuaJIT state, RLIMIT_DATA 1 GiB and RLIMIT_CPU 60 s, the kernel's search paths, the load inside watchdog::outside, a searcher that refuses tl. Owner 12-02 accepted the wait at the first load of a changed user .tl file. Waits for TASK-617's language decision.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A user .tl load starts one process, a second load none (a count)
- [x] #2 The kernel's Lua state never loads tl (a test)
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
12-15: the language question of TASK-617 is settled by accepted ADR 0128 (the shell stays on LuaJIT and Teal; Luau is not adopted now). This ticket can start.

From TASK-621 (merged): the seam is paw.lang.compile: built folders, then the user cache, then spec.compile. This ticket replaces the tl spec's compile, paw.lang.check and paw.lang.build with the tool process. The kernel still loads tl for user .tl files, for paw.lang.check (:checkhealth teal, tests/teal.lua, tools/tlcheck.lua), and in the paw process that runs tools/lang-build.lua at build time.

Report in; flake package built and checked; in the merge queue.

Merged. First load of a changed user .tl file waits median 69.4 ms (59.0 to 81.0, 30 loads); kernel thread 0.20 M instructions; a second load starts no process. Flake package built: 41 compiled files, paw lang check runs. Architecture 06, 07, 08, 11 and ADR 0125 updated. Skill lines (teal 55 and 63, paw-extension 109) go to the owner. Follow-up 838 (m-18).
<!-- SECTION:NOTES:END -->

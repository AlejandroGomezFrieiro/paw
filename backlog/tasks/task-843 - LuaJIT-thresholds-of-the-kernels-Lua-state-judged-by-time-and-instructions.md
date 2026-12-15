---
id: TASK-843
title: LuaJIT thresholds of the kernel's Lua state, judged by time and instructions
status: To Do
assignee: []
created_date: '2026-12-15T22:21:00Z'
labels:
  - agent:worker
  - performance
milestone: m-18
dependencies: []
priority: low
ordinal: 1098000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The piano roll open work measured hotloop=500 and hotexit=50 in runtime/lua/paw/jit.tl: over the 36 keys of the release keys bench the total went down 2.5 % (1085.6 to 1058.3 M instructions), but h went from 10.2 to 13.7 M and close (Esc, :q) from 27.5 to 33.0 M, because their traces compile in that key. The old note in jit.tl measured time, not instructions. Decide the thresholds by the p95 time of each key and by instructions together, on the release keys bench, 3 runs.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A table of each key of the bench at the current and the proposed thresholds, time p95 and instructions, 3 runs
- [ ] #2 The thresholds change only when no key gets slower than the 100 ms rule allows and the total improves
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

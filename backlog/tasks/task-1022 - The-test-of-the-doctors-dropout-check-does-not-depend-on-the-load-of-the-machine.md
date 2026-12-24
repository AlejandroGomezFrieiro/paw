---
id: TASK-1022
title: >-
  The test of the doctor's dropout check does not depend on the load of the
  machine
status: Done
assignee: []
created_date: '2026-12-24T05:29:00Z'
updated_date: '2026-12-24T08:47:00Z'
labels:
  - agent:worker
milestone: m-25
dependencies: []
priority: medium
ordinal: 1294000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The live test "the doctor's dropout check runs, reports its numbers and takes its file away" (extensions/doctor/tests.lua) needs a status that is not fail. The check gives fail when the peak of the processor load of the audio is more than 95 % (extensions/doctor/lua/doctor/checks.lua, dropouts). On 2026-12-24 it failed in the plugin suite with "0 xruns and 0 late blocks in all; CPU at most 101%" while a build ran beside it, and then passed 10 of 10 times on the branch and on main. The check is right for a musician's machine. The test measures our machine.
Give the verdict of the check a function of its own (from the numbers of the two runs to the status, the text and the warnings), test its limits with literal numbers, and let the live test check only that the runs give their numbers and take the file away. Look for other live tests that judge a time or a load in the same way.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The verdict of the dropout check has a table test with numbers on each side of each limit
- [x] #2 The live test does not read the verdict, and passes 20 times while a build uses all the cores
- [x] #3 The report lists the other live tests that depend on the load, and each is fixed or has a reason
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [x] #1 Each acceptance criterion is met, and the notes give its evidence
- [x] #2 Tests: each change of behavior has a test (real keys for a UX change); tests are sealed and do not depend on time; prune-tests is applied
- [x] #3 Checks pass: clippy 0 warnings, tlcheck, luacheck, fmtcheck, testlint, layers, apidoc check, Vale 0 alerts on changed Markdown
- [x] #4 Docs: each page the change made untrue is fixed; the notes give the stale-docs search; generated files are generated, not edited
- [x] #5 Architecture: a contract change is in the architecture documentation; a design change has a proposed ADR
- [x] #6 Report: it starts with Changes for the orchestrator (file, place, exact edit), then commits, evidence, tests to run after the build, before and after screens for a UX change, owner questions
- [x] #7 Hygiene: no ticket ids or backlog paths in tracked files; commit trailer; no process left running; paw-gui not touched
- [x] #8 Orchestrator: merged on main; affected tests and the full suite pass; the changes for the orchestrator are applied
<!-- DOD:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Merged on main (2026-12-24). Merge checks, the plugin suite and nix flake check pass.
<!-- SECTION:NOTES:END -->

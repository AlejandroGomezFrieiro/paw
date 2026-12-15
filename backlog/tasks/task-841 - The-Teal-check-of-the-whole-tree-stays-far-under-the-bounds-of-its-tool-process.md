---
id: TASK-841
title: >-
  The Teal check of the whole tree stays far under the bounds of its tool
  process
status: Done
assignee: []
created_date: '2026-12-15T19:50:00Z'
updated_date: '2026-12-15T20:48:00Z'
labels:
  - agent:worker
  - tests
milestone: m-24
dependencies: []
priority: high
ordinal: 1096000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Since the compiler runs in its tool process (RLIMIT_CPU 60 s), tools/tlcheck.sh sends all 515 .tl files to one process. That check uses about 45 s of processor time on a quiet machine (55 s wall, 2026-12-15), and the merge check of a GIF branch failed with 'the Teal compiler stopped: it used its 60 s of processor time' under load. The cost grows with the tree, so the bound is a flake. Fix the cause: paw.lang.check splits a large list of files into batches, each in its own tool process, so that each batch uses a small part of the bound. Batches may run in parallel, a few at a time. The problems stay sorted by file and line, and the result is the same as one check.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 tools/tlcheck.sh starts more than one tool process for the whole tree, and no process uses more than a quarter of RLIMIT_CPU (measured, 3 runs)
- [x] #2 A test proves that a check of many files gives the same problems as the same files checked in one process (a count of processes, no time)
- [x] #3 tools/tlcheck.sh and the flake's teal check pass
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
Report in: paw.lang.check splits into batches of 64, one tool process each; tlcheck starts 9 processes for 515 files. Largest batch 7.74/6.61/7.08 s user (3 runs), a quarter of the bound is 15 s. Total 65 s user, 78 s wall on a loaded machine. Test in tests/teal.lua counts processes (1 at batch 100, 3 at batch 2) and compares the problems. Batches run in sequence: api.lang_tool is synchronous. In the merge queue; 836 merges after it.

Merged.
<!-- SECTION:NOTES:END -->

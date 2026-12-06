---
id: TASK-591
title: 'm-23 R5: mixer and piano roll rows from Rust'
status: To Do
assignee: []
created_date: '2026-12-02T07:04:00Z'
updated_date: '2026-12-06T19:54:00Z'
labels:
  - agent:worker
  - perf
  - m-23
milestone: m-23
dependencies:
  - TASK-587
priority: high
ordinal: 859000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The pattern of R1 for the mixer and the piano roll. Target: j in the mixer 81 M to <= 25 M instructions; mixer on 185 M and roll open 169 M to <= 80 M. Measure with bench/profile drive.py keys --alloc --counters and drive.py heap before and after (instructions and kB of Lua: load-independent). Read ADR 0120 (architecture/decisions) and the TASK-586 section of bench/RESULTS.md.
<!-- SECTION:DESCRIPTION:END -->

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
12-02: waits for TASK-617 (Rust draws, Lua describes), which may absorb or change it.

12-06: absorbed by TASK-650 (roll, D7) and TASK-651 (mixer, D8) of the TASK-617 plan (ADR 0127). Close when both merge.

Absorbed by TASK-650 (the roll half: Enter on a clip under 20 M) and TASK-651 (the mixer half: j under 1 M). Their targets are stricter than the targets here (mixer j 25 M, roll open 80 M). Archived, no work left here.
<!-- SECTION:NOTES:END -->

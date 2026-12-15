---
id: TASK-829
title: The kernel thread runs 50 % more instructions while the song plays since 12-14
status: Done
assignee: []
created_date: '2026-12-15T02:26:00Z'
updated_date: '2026-12-15T06:03:00Z'
labels:
  - agent:builder
  - performance
milestone: m-25
dependencies: []
priority: high
ordinal: 1084000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found by the idle work (12-15): on the large song in the terminal, the kernel thread runs 40.6 to 42.8 M instructions/s at 8db673d against 27 to 29 M at 473cd9c (bench/results/response-2026-12-14.jsonl), with the same bytes and frames. An A/B shows main has it, so a change merged between the two made it (candidates: the visual hierarchy painter with dim silent parts and the recording playhead, the colour depth, the param lane cache). Profile first (bench/profile), bisect if the profile does not name it, then fix the cause.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The kernel thread on the large song while playing is back within 10 % of 28 M instructions/s, or the report names a cost that is worth it and the owner agrees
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
Merged. Kernel thread on the large song while it plays: 28.05-28.20 M instructions/s (main before 41.7-42.5, 473cd9c 28.6-28.8; 3 runs each). Cause: Highlights::get made the depth form on each call, and a per-frame pass over all cells. ADR 0176 accepted. Follow-up TASK-832.
<!-- SECTION:NOTES:END -->

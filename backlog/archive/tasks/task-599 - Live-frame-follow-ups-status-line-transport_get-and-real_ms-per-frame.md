---
id: TASK-599
title: 'Live frame follow-ups: status line, transport_get and real_ms per frame'
status: To Do
assignee: []
created_date: '2026-12-02T08:27:00Z'
updated_date: '2026-12-06T19:54:00Z'
labels:
  - agent:worker
  - m-23
  - perf
milestone: m-23
dependencies: []
ordinal: 867000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From m-23 R6 (2026-12-02). While playing, a live frame still spends about 300 K instructions in the status line, reads transport_get once (18 K), and the limit guards and the collector in kernel.timer make about 37 real_ms calls a frame. Also: no test checks live_changed (the flag that decides if the kernel sends a frame); bench/profile/live.lua uses syscall 298 (x86_64 only). Confirm the kernel-thread share while playing on a quiet machine with compare.py (target 3 % or less, ADR 0120 guard).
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

12-06: absorbed by TASK-643 (writer dirty rows, D3a) and TASK-648 (status line and live frames, D5) of the TASK-617 plan.

Absorbed by TASK-648 (status line and live frames in Rust: a frame under 0.3 M, 0 render_live). The three points that its criteria do not name are in a note of TASK-648. Archived, no work left here.
<!-- SECTION:NOTES:END -->

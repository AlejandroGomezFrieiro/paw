---
id: TASK-587
title: 'm-23 R1: arrange rows from Rust'
status: Done
assignee: []
created_date: '2026-12-02T07:04:00Z'
updated_date: '2026-12-02T11:58:00Z'
labels:
  - agent:builder
  - perf
  - m-23
milestone: m-23
dependencies:
  - TASK-562
priority: high
ordinal: 855000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
A typed function (ADR 0118 pattern, after TASK-562 types clips and parts) gives the rows of a window range: clip spans (id, start, length, name, kind, color role, flags) and the return role of a part. paw.nest.returns and its five callers, and arrange row_clips/draw_rows, stop calling clip_list/part_get/lane_list per row. Teal paints the rows from the data (one view for both frontends). Target: j,k,w,b 53-62 M instructions to <= 20 M, 2.5 MB Lua to <= 0.5 MB; G, gg, +, - 192-246 M to <= 80 M; no C samples in nest.returns. A Rust painter of the clip band only if the data form misses the target. Measure with bench/profile drive.py keys --alloc --counters and drive.py heap before and after (instructions and kB of Lua: load-independent). Read ADR 0120 (architecture/decisions) and the TASK-586 section of bench/RESULTS.md.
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
Reported 12-02. Its fix of the harmony step (442222d) moved to TASK-602. Merge held until TASK-602 and TASK-603 are on main (owner gate: robust tests before a release).

On main in merge c484bf86af29e (2026-12-02), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

---
id: TASK-592
title: 'm-23 R6: live frame values while playing'
status: Done
assignee: []
created_date: '2026-12-02T07:04:00Z'
updated_date: '2026-12-02T08:51:00Z'
labels:
  - agent:worker
  - perf
  - m-23
milestone: m-23
dependencies: []
priority: high
ordinal: 860000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The values a live frame needs while playing come from Rust in one compact call. Target: kernel thread while playing 4.5-5.3 % of a core to <= 3 % (with spread and load), Lua per live frame <= 20 kB. Measure with bench/profile drive.py keys --alloc --counters and drive.py heap before and after (instructions and kB of Lua: load-independent). Read ADR 0120 (architecture/decisions) and the TASK-586 section of bench/RESULTS.md.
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
2026-12-02: spawned (m-23, ADR 0120).

2026-12-02: reported on branch task-592-r6-live-frame-values (ac6fa28, c3c0822, merge 681b8e9). Kernel instructions per live frame 1 570 K to 793 K (render_live 1 310 K to 513 K): playhead stamp is its column; Grid::live_keep and live_seal shortcuts; paw.api.live_frame read once per frame by paw.ui.live_values. Lua per live frame 10.3 to 11.05 kB (target 20). Percent of a core not shown (load 15-25); by the ratio about 2.5-2.8 %: confirm on a quiet machine. Follow-ups: status line 300 K a frame, transport_get per frame, 37 real_ms calls a frame. In review.

On main in merge 259327c0a7f12 (2026-12-02), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

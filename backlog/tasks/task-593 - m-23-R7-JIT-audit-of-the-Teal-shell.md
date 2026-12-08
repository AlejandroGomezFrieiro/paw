---
id: TASK-593
title: 'm-23 R7: JIT audit of the Teal shell'
status: Done
assignee: []
created_date: '2026-12-02T07:04:00Z'
updated_date: '2026-12-08T20:11:00Z'
labels:
  - agent:worker
  - perf
  - m-23
milestone: m-23
dependencies:
  - TASK-590
priority: high
ordinal: 861000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
After R1 to R4. The interpreter share (25-45 % now) and the aborted traces per key; fix what is not compiled on the hot keys. Target: interpreter share <= 20 % on moves. Measure with bench/profile drive.py keys --alloc --counters and drive.py heap before and after (instructions and kB of Lua: load-independent). Read ADR 0120 (architecture/decisions) and the TASK-586 section of bench/RESULTS.md.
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
12-02: measure the baseline again after TASK-615; the collector change differs from main by less than the 17 percent spread between runs.

12-06: after TASK-642 and TASK-648, audit only the Lua that stays (actions, listeners, hooks). Measure: interpreter <= 20 % in that Lua.

12-08: audit done. The target of 20 percent is not reachable by local fixes: the median share over 25 hot keys stays 44 to 51 percent, because each Lua key runs its handler and a whole Lua frame of more than 100 functions. Fixed: 45 trace stops (UCLO and FNEW in roles.cells, extmarks.within, timegrid.new). Decision: the target is replaced by the root fix, the keys that still call Lua move to the kernel (TASK-723). Two more closure fixes in TASK-724.

On main in merge 29db6ef7d55fd (2026-12-08), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

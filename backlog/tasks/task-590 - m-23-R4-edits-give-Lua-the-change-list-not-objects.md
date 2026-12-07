---
id: TASK-590
title: 'm-23 R4: edits give Lua the change list, not objects'
status: Done
assignee: []
created_date: '2026-12-02T07:04:00Z'
updated_date: '2026-12-07T06:13:00Z'
labels:
  - agent:builder
  - perf
  - m-23
milestone: m-23
dependencies:
  - TASK-589
priority: high
ordinal: 858000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
After R1 to R3. An edit hands Lua the change list (ADR 0116) and not whole objects. Target: dd 530 M to <= 250 M instructions, 17 MB to <= 5 MB Lua; u 305-399 M to <= 150 M. Measure with bench/profile drive.py keys --alloc --counters and drive.py heap before and after (instructions and kB of Lua: load-independent). Read ADR 0120 (architecture/decisions) and the TASK-586 section of bench/RESULTS.md.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 ':%quantize' on 50 000 notes allocates under 5 MB of Lua (73 MB now, drive.py --alloc)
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
12-02: waits for TASK-617 (Rust draws, Lua describes), which may absorb or change it.

12-06: stays (the change list to Lua). Its view part is absorbed by TASK-646 (D4b, arrange painter) of the TASK-617 plan.

On main in merge 8adc26c83d85f (2026-12-07), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

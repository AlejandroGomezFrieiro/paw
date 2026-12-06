---
id: TASK-521
title: 'Mixer: the column cache redraws every column twice after a layout change'
status: Done
assignee: []
created_date: '2026-11-30T21:28:00Z'
updated_date: '2026-12-06T09:15:00Z'
labels:
  - agent:worker
  - performance
milestone: m-18
dependencies: []
priority: low
ordinal: 789000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found by TASK-445. With the mixer 24 rows or taller beside a short devices window, the first two draws of the same screen both redraw every column (8, 0, 0, 0 over four draws). Not the highlight groups, not fit_rows. tests/mix_graph.lua draws once more before it counts. Find the cause and remove the extra draw from the test.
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
12-06 triage: overtaken by TASK-651 (D8: the mixer in Rust); the Lua column cache goes.
<!-- SECTION:NOTES:END -->

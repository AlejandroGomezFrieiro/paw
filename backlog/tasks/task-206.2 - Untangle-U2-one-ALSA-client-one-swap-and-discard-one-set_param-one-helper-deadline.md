---
id: TASK-206.2
title: >-
  Untangle U2: one ALSA client, one swap-and-discard, one set_param, one helper
  deadline
status: Done
assignee: []
created_date: '2026-12-16T13:56:00Z'
updated_date: '2026-12-16T19:57:00Z'
labels:
  - agent:builder
  - untangle
  - size-L
  - engine
milestone: m-22
dependencies: []
parent_task_id: TASK-206
priority: high
ordinal: 1126000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Part U2 of the untangle run. The decision log and the area lists are in .orchestrator/untangle (the orchestrator gives the absolute path in the brief): decisions.md, and the area file named here. Do the fixes: area-crates.md Fix 4, 5, 6, 7, 13. Behavior stays the same, except bugs that the refactor fixes; no backward compatibility. Each fix removes the special cases that it makes unneeded. Own only the files of the part (decisions.md, table of parts). Audio thread: no lock, no allocation, no wait. The MIDI output loop must not wake at rest (no sleep poll).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Each named fix is done, or the report gives the reason to keep it; each Groma duplicate of the part is fixed or given a reason
- [x] #2 The full checks of the merge pass (suite, Rust tests, flake check); paw-gui is not changed (say if its build breaks)
- [x] #3 The docs and architecture lines that name a moved file or a changed contract are updated; Vale 0 alerts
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
Starts after TASK-227.1 merges: both change the ALSA client of paw-engine (midi_out.rs).

Reviewed: F4 F5 F6 F7 F13 done; ADR 0195 accepted (one non-blocking wake of a helper thread that sleeps; 0174 amended). MIDI threads wait with no timer. Render gate bit-identical. Two leftovers to U12; the flaky samples test to its own ticket. Owner: check MIDI out once on real ports.

Merged (5538fa4). Flake check and full suite passed.
<!-- SECTION:NOTES:END -->

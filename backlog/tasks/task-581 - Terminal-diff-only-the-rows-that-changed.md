---
id: TASK-581
title: 'Terminal: diff only the rows that changed'
status: Done
assignee: []
created_date: '2026-12-02T05:51:00Z'
updated_date: '2026-12-06T09:15:00Z'
labels:
  - agent:builder
  - perf
milestone: m-18
dependencies: []
ordinal: 849000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
While a song plays, a frame changes about 3 cells. But the terminal writer thread compares all 10 472 cells (187x56) with the frame on the screen (about 37 us a frame), and the kernel copies all cells into the slot (6 us). A set of changed rows from the grid would make both cost the size of the change. Measure with bench/profile compare.py play. From the fix of the writer thread on 2026-12-02.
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
12-06 triage: duplicate of TASK-643 (D3a of the TASK-617 plan).
<!-- SECTION:NOTES:END -->

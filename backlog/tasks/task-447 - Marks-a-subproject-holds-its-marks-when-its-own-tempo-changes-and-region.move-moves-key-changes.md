---
id: TASK-447
title: >-
  Marks: a subproject holds its marks when its own tempo changes, and
  region.move moves key changes
status: Done
assignee: []
created_date: '2026-11-29T17:45:00Z'
updated_date: '2026-12-01T05:53:00Z'
labels:
  - agent:builder
  - marks
milestone: m-10
dependencies:
  - TASK-436.1
priority: medium
ordinal: 711000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Follow-ups of marks A. When the tempo of a subproject changes, its marks must keep their musical place. region.move must move the key changes inside the region.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A tempo change in a subproject keeps its marks on their musical positions, with a Rust test
- [ ] #2 region.move moves the key changes of the region with the notes, undone in one step, with a test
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
2026-12-01: builder spawned.

2026-12-01: reported, both ACs met (Rust tests, real-key tests :nest.time and :region.move, one undo step each). Decided: AC2 reads 'with the marks' (region.move never moves notes); a nest's held time counts from its first block. No ADR (applies 0058). Merge queue after 452.

On main in merge 2745eeb299e7 (2026-12-01), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

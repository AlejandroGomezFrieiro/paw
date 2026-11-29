---
id: TASK-412
title: 'Test fix: the nest.md 3.9 round trip compares raw take ids'
status: To Do
assignee: []
created_date: '2026-11-29T08:32:00Z'
updated_date: '2026-11-29T08:32:00Z'
labels:
  - agent:worker
  - tests
  - bug
milestone: m-6
dependencies: []
priority: high
ordinal: 481000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found by TASK-408: tests/nest.lua:1171 fails on main (b69c2ac6): clip_lanes active/take 6351 vs 6333, the comparison does not normalize the ids ('ids aside'). A red test on main hides real failures: fix the comparison so that ids are normalized as the guide says, and check that the round trip still guards the content.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 tests/nest.lua 'the round trip of nest.md 3.9' passes on main, and fails if a take's content changes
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
Orchestrator: starts after TASK-309 merges (it changes takes and lanes in the model; the fix may change or vanish).
<!-- SECTION:NOTES:END -->

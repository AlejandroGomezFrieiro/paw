---
id: TASK-846
title: Enter on a clip opens the piano roll in under 20 M instructions (the rest)
status: To Do
assignee: []
created_date: '2026-12-15T22:54:00Z'
updated_date: '2026-12-22T07:25:00Z'
labels:
  - agent:builder
  - performance
milestone: m-18
dependencies:
  - TASK-843
  - TASK-844
  - TASK-845
priority: low
ordinal: 1101000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The first pass cut Enter on a clip from 31.2 M to 25.2 M instructions (release keys bench, 3 runs). The rest of the goal: 843 (LuaJIT thresholds, 21.4 M with them), 844 (Highlights::get hash, about 2 M on a full-window draw) and 845 (paw.limit.named, about 1.4 M on Enter). Owner to decide whether 20 M stays the goal.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Release keys bench: Enter on a clip under 20 M instructions, with the spread of 3 runs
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
PO 2026-12-16: stays after the API lock (m-25 speed). Its deps 843, 844 and 845 are in m-18: move them to m-25 when this starts.

2026-12-22: after the first release. The reviews point to faults and not to speed.
<!-- SECTION:NOTES:END -->

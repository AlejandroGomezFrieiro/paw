---
id: TASK-453
title: Session as a composition of its parts (DP8)
status: Done
assignee: []
created_date: '2026-11-29T17:52:00Z'
updated_date: '2026-12-01T06:06:00Z'
labels:
  - agent:builder
  - deepening
milestone: m-10
dependencies:
  - TASK-312.2
priority: low
ordinal: 717000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Deepening review candidate 8. Deepening review 2026-11-29: https://claude.ai/artifact/BA73QsK4AiRK7GWpSBTYz9. Session has 33 fields that fall into groups that share no state (engine link, recording, render, file watch, transport); each module adds a field, so the struct is a merge point. After DP2 (in MX-2) gives the engine side its own seam. Each group owns its state; Session only composes them.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Each group of Session state is its own struct with its own file. Session holds the groups and splits borrows.
- [ ] #2 A new subsystem adds its group and no field to Session.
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
2026-12-01: builder spawned on the TASK-452 branch.

2026-12-01: reported, both ACs met (22 fields, each a group; ast-grep rule session-field-group refuses a loose field). No behavior change: 1216 Rust tests, render gate 18/18, full suite 220. No ADR. Merge queue after TASK-447.

On main in merge a69d7311cdde (2026-12-01), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

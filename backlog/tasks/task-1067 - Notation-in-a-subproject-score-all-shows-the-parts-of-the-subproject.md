---
id: TASK-1067
title: 'Notation: in a subproject, :score all shows the parts of the subproject'
status: To Do
assignee: []
created_date: '2026-12-30T16:40:00Z'
updated_date: '2026-12-30T20:31:00Z'
labels:
  - bug
  - extensions
  - agent:worker
milestone: m-29
dependencies:
  - TASK-1056
priority: medium
ordinal: 1339000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From TASK-1047 (2026-12-30), also on main. In a subproject, :score all shows the parts of the outer song. P.instruments and P.view_layout in parts.lua read paw.parts().
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 With znn into a block, :score all shows the parts of that subproject and an edit there goes to them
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
Gate (owner, 2026-12-30): terminal and keys first. Each feature works in cells with no pictures, by operators, text objects, popovers and Ex, with count, . and u, before the engraved page.

Start after TASK-1056, because both change parts.lua.
<!-- SECTION:NOTES:END -->

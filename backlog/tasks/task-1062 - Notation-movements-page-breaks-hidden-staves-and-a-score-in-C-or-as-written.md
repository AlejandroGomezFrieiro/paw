---
id: TASK-1062
title: >-
  Notation: movements, page breaks, hidden staves, and a score in C or as
  written
status: To Do
assignee: []
created_date: '2026-12-30T15:10:00Z'
updated_date: '2026-12-30T16:46:00Z'
labels:
  - agent:builder
  - extensions
milestone: m-29
dependencies:
  - TASK-1055
  - TASK-1057
documentation:
  - backlog/docs/designs/professional-notation.md
priority: high
ordinal: 1334000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Bundle 10 of the design of professional notation. ADR 0291. The owner first decides on the move to Rust (ADR 0007). A command does all of its work or none.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Two movements print with titles, their own bar numbers and page breaks.
- [ ] #2 Empty staves hide.
- [ ] #3 The score prints in C and as written.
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
<!-- SECTION:NOTES:END -->

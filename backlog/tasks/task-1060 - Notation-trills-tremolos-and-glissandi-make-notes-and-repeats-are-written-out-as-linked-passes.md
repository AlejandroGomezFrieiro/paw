---
id: TASK-1060
title: 'Notation: trills, tremolos and glissandi make notes'
status: To Do
assignee: []
created_date: '2026-12-30T15:10:00Z'
updated_date: '2026-12-30T20:31:00Z'
labels:
  - agent:builder
  - extensions
milestone: m-29
dependencies:
  - TASK-1059
documentation:
  - backlog/docs/designs/professional-notation.md
priority: medium
ordinal: 1332000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
First half of bundle 8 of the design of professional notation. ADR 0288 decisions 5 to 8. The repeats are a different ticket. A command does all of its work or none.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A trill, a tremolo and a glissando sound, and the page shows one note.
- [ ] #2 The project with these notes plays without the extension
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

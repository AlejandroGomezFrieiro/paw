---
id: TASK-484
title: >-
  Curve editor CE0: the text of a curve (textbuf kind, plan, units, \T, dashed
  preview, curvebind)
status: To Do
assignee: []
created_date: '2026-11-30T15:29:00Z'
updated_date: '2026-12-11T21:29:00Z'
labels:
  - agent:builder
  - ux
milestone: m-19
dependencies:
  - TASK-482
priority: medium
ordinal: 752000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Part 4 of the design. The syntax of a line comes from the language of TASK-482. Design: backlog/docs/designs/curve-editor.md (approved 2026-11-30).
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
2026-11-30: the language is approved. CE0 uses the key lines of part 4.1 of the animation design as a subset; AN1 later moves the parser and printer into paw-curve.
<!-- SECTION:NOTES:END -->

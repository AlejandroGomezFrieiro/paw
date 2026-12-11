---
id: TASK-490
title: >-
  Animation AN0: the user experience of curves, formulas and motion clips,
  designed deep before the build (real screens, the first hour of a musician,
  errors, K, the dope sheet, teaching in the tutor)
status: To Do
assignee: []
created_date: '2026-11-30T15:42:00Z'
updated_date: '2026-12-11T21:29:00Z'
labels:
  - design
  - ux
  - agent:builder
milestone: m-20
dependencies: []
priority: medium
ordinal: 758000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Owner: easy to use and intuitive. Design first, with screens at 80x24 and 120x40 and real-key walkthroughs of each mechanism (link, anchor, motion clip, formula). Refine the language from what the walkthroughs find. The owner reviews the screens. Design: backlog/docs/designs/animation-and-automation.md (approved for now 2026-11-30; refine as needed).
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

---
id: TASK-787
title: 'The mode pill names the variant of insert mode: INSERT, GRAB, STEP'
status: Done
assignee: []
created_date: '2026-12-13T18:07:00Z'
updated_date: '2026-12-13T19:59:00Z'
labels:
  - agent:builder
  - ux
  - pianoroll
milestone: m-25
dependencies: []
priority: high
ordinal: 1042000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
ADR 0170 decision 2 (design: .orchestrator/reports/ROLL-MODES-DESIGN.md and architecture/decisions/0170). A view gives the name of its insert variant (mode_name); the status line mode component and Modal.name show it in place of INSERT; the theme can style a variant. Core names INSERT, GRAB, STEP; notation gives PUSH and REPITCH. Coordinate with TASK-766 (the REC pill): one component owns the pill text.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A table test of the names in each variant, also short names under 80 columns
- [ ] #2 Two seats keep separate names
- [ ] #3 The notation extension's PUSH and REPITCH show in the pill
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
12-13 owner tried the browser prototype of the roll modes and approved it ('precisely this'). Reference: .orchestrator/prototypes/roll-modes.html (keys, messages, stop-together, BS, C-u, dot, visual I/A, step). Match its behaviour; paw's own look and messages win where they differ.

12-13 report: 6874224, 026e66e; paw.statusline.mode_name owns the pill text; STEP in the roll, PUSH/REPITCH (PSH/RPT) in notation; 3 real-key tests with mutations; full suite 224/224. Review and merge check next.

12-13: merged (review MERGE, small round: log once, redraw rule; merge check all passed). 08-concepts paragraph added.
<!-- SECTION:NOTES:END -->

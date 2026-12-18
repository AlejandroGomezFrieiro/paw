---
id: TASK-881
title: >-
  Split the saved layouts, ui.tl layers and the scope picker after a contract
  decision
status: To Do
assignee: []
created_date: '2026-12-17T23:41:00Z'
labels:
  - agent:builder
  - untangle
milestone: m-18
dependencies: []
priority: low
ordinal: 1153000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From U9 F12 (12-18). Measured and not split, because each needs a contract decision first: (1) saved layouts of paw.layout (as_tabs, project_screen, start, layouts, save, layout_spec, load, layout_names) into a module: public paw.layout.* functions, and a require of paw.layout from the new module loops; (2) the layers of ui.tl: public paw.ui.* functions; (3) the picker and commands of scope.tl use 10 private locals; (4) Scope, Fold, Window and LayoutBuffer stay in contracts.tl, because no lower layer allows the move. The report of the untangle part U9 has the numbers.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A proposed ADR decides the public names of each split, or the ticket is closed with the reason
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

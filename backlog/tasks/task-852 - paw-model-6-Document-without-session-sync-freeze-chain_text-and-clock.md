---
id: TASK-852
title: 'paw-model 6: Document without session, sync, freeze, chain_text and clock'
status: Done
assignee: []
created_date: '2026-12-16T02:13:00Z'
updated_date: '2026-12-16T06:12:00Z'
labels:
  - agent:builder
  - refactor
milestone: m-22
dependencies:
  - TASK-851
priority: high
ordinal: 1107000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Document has 11 279 lines and 122 model references, and reaches 8 higher modules. Cut its edges to session, sync, freeze, chain_text and clock. Size L: split again at the start.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Document names no session, sync, freeze, chain_text or clock, and the suite passes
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
Report in: commits 4b22a15e and merge 4acf6012. Document moved to crate::document and names only model, history, edits, attr_map, clipfile, events and paw-types; new ast-grep rule document-names-model-side (main's document gives 26 errors). Moves: freeze -> model/freeze; sync/compose -> model/project_graph; nest places -> model/nest/placed; ScheduleTime and MAX_PAIRS -> paw-types. nextest 1314 passed; suite 233. Tests only moved, no assertion changed (rust-testing not loaded; accepted for a pure move). Step 7 must make the pub(crate) fields of Document pub or give accessors. In the merge queue.

Merged. Architecture 04, 05, 06, 08, 11, 13 and the ADR paths updated.
<!-- SECTION:NOTES:END -->

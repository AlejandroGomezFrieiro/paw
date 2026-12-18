---
id: TASK-851
title: >-
  paw-model 5: history, edits, attr_map, clipfile and events without session,
  keymap, view_state, props and paw_engine
status: Done
assignee: []
created_date: '2026-12-16T02:13:00Z'
updated_date: '2026-12-16T04:51:00Z'
labels:
  - agent:builder
  - refactor
milestone: m-22
dependencies:
  - TASK-850
priority: high
ordinal: 1106000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
history takes the clock as an argument; db_to_gain and midi_out move to paw-types. Size M.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 history, edits, attr_map, clipfile and events name no session, keymap, view_state, props or paw_engine, and the suite passes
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
Report in: commit bb2994b1. history, edits, attr_map, clipfile and events name only model and each other, no paw_engine; new ast-grep rule model-side-names-higher-layer (on main's files 9 errors). history takes the clock as an argument; MidiEv, Switch, Switches to paw-types played.rs; scope levels and parts_of to model/scope.rs. nextest 1313 passed; suite 232. In the merge queue.

Merged. Architecture 05, 08, 13 updated.
<!-- SECTION:NOTES:END -->

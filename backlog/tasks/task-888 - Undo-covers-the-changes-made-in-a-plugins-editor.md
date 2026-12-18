---
id: TASK-888
title: Undo covers the changes made in a plugin's editor
status: Done
assignee: []
created_date: '2026-12-18T13:03:00Z'
updated_date: '2026-12-18T19:34:00Z'
labels:
  - agent:builder
  - plugins
  - undo
milestone: m-27
dependencies: []
priority: high
ordinal: 1160000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found in a user evaluation of 2026-12-18: an agent made a 51-part song with real plugins as a musician. In Surge XT's editor a knob moved by mistake; u then undid 'add Surge XT to Bass DI', and <C-r> brought the device back with its default patch: the patch and each editor change were lost. A change in the editor is no undo step, so u jumps over it. REAPER makes each knob move an undo point. Design first: a gesture (beginEdit to endEdit, or the CLAP gesture events) is one undo step with the plugin's state or the parameter values; redo of an add brings back the state the device had.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Design and a proposed ADR before code: undo steps of editor gestures, and the state kept by an undo of add-device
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
12-18: design done; ADR 0215 accepted (amends 0040). Build plan B1-B6 in the orchestrator's report; B1 measures the memory of the value-before walk first. Decisions: label with the part only when two devices share a name; no timer (values with no gesture join one step until a boundary); read back before undo only for devices whose window is or was open.

Merged 2026-12-18 with the evaluation fixes (owner: merge without the flake check to start the second evaluation).
<!-- SECTION:NOTES:END -->

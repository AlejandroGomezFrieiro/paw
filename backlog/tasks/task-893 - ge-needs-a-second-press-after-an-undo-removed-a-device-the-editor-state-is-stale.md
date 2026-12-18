---
id: TASK-893
title: >-
  ge needs a second press after an undo removed a device: the editor state is
  stale
status: To Do
assignee: []
created_date: '2026-12-18T13:03:00Z'
updated_date: '2026-12-18T21:37:00Z'
labels:
  - agent:worker
  - bug
  - plugins
milestone: m-25
dependencies: []
priority: low
ordinal: 1165000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found in a user evaluation of 2026-12-18: an agent made a 51-part song with real plugins as a musician. ge once did nothing and the second ge opened the editor: ge is a toggle, and after undo and redo removed and added the device, paw still thought the old editor was open.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Test: add a device, undo, redo, ge opens the editor at the first press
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
Second evaluation: the first ge on MODO, Loki and SINE opens nothing, the second opens; also Loki's window opens half off the screen and takes no click.
<!-- SECTION:NOTES:END -->

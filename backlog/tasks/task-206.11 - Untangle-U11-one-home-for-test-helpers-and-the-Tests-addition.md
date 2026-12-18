---
id: TASK-206.11
title: 'Untangle U11: one home for test helpers, and the Tests addition'
status: Done
assignee: []
created_date: '2026-12-16T13:57:00Z'
updated_date: '2026-12-18T11:10:00Z'
labels:
  - agent:builder
  - untangle
  - tests
  - size-L
milestone: m-22
dependencies:
  - TASK-206.9
  - TASK-206.10
  - TASK-206.12
  - TASK-206.13
  - TASK-206.14
  - TASK-206.15
  - TASK-206.16
parent_task_id: TASK-206
priority: high
ordinal: 1135000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Last part of the untangle run, after all other parts merge. .orchestrator/untangle: decisions.md, area-ext-tests.md F1, F2, F8, F11, and the Tests list of each area file. Use the skill prune-tests: remove tests that repeat the implementation or cannot fail; rewrite tests tied to internals to depend on behavior. Cuts are judged by lines and time, not count; an old body moved into one test is not a cut.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Each test cut or rewrite names its reason in the report; a mutation shows each rewritten test can fail
- [x] #2 The full suite and Rust tests pass; suite time and test lines before and after are in the report
- [x] #3 No helper is defined in more than one test file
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
12-18: checkpoint merged (ea5cf85): helpers in tests/tools/helpers.lua with the lint rule testhelpers; -831 Lua test lines; suite wall 122 -> 110 s. Owner skill edits: lua-testing SKILL.md line 273 (the lint runs in the commit hook and nix flake check), a helpers.lua row, T.need.

12-18: final merged (85830ae; flake ok). F2 day files moved, F8 kernel state fingerprint (ADR 0214 accepted), lint rule internal, roll_paint split, review fixes (restore every kind, watchdog, history test back). -1018 Lua test lines over both halves. Owner skill edits pending: lua-testing SKILL.md 112-117 (leak check text, exact text in the report part 1), :273, a helpers.lua row, T.need.
<!-- SECTION:NOTES:END -->

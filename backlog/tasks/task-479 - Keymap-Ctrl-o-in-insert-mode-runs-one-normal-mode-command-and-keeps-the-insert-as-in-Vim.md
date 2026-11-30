---
id: TASK-479
title: >-
  Keymap: Ctrl-o in insert mode runs one normal-mode command and keeps the
  insert, as in Vim
status: Done
assignee: []
created_date: '2026-11-30T13:58:00Z'
updated_date: '2026-11-30T16:19:00Z'
labels:
  - agent:worker
  - ux
milestone: m-15
dependencies:
  - TASK-417
priority: low
ordinal: 747000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found by TASK-417. Today Ctrl-o in insert mode goes to normal mode and ends the insert. With the insert field of mode.changed (hold, resume), Ctrl-o can hold the insert for one normal-mode command and resume it, with one undo step for the whole insert.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Ctrl-o in insert mode runs one normal-mode command and returns to insert, with no insert end and one undo step. Evidence: a real-key test with u
- [ ] #2 Docs: insert-mode.md and keys.md tell it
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
2026-11-30: worker started.

2026-11-30: the worker found Ctrl-o bound in three views with the bug. Decided: one keymap function that holds the insert for all five places; Esc cancels the command and resumes the insert (ADR 0088 amendment). Worker continues.

2026-11-30: reported (insert_once in the keymap, five places, tests). Its suite run did not finish; the merge checks run the full suite.

On main in merge 43b1d292b705 (2026-11-30), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

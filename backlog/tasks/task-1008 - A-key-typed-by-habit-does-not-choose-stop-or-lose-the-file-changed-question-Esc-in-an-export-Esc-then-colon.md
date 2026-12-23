---
id: TASK-1008
title: >-
  A key typed by habit does not choose, stop or lose: the file-changed question,
  Esc in an export, Esc then colon
status: Done
assignee:
  - '@paw-builder'
created_date: '2026-12-23T18:23:00Z'
updated_date: '2026-12-23T21:38:00Z'
labels:
  - agent:builder
  - keys
  - ux
milestone: m-25
dependencies: []
priority: high
type: bug
ordinal: 1280000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Fourth symph review (2026-12-23), section 4, items 1, 2 and 4, checked in the code.
(1) A file changes outside paw, and the question "read again? y reads it, n keeps paw's" shows. Any key other than y and n closes it. runtime/lua/paw/external.tl (M.act) then calls M.keep(), as for n. project_keep_changes accepts the changed files, so the next :w writes over them and does not refuse. The reviewer lost an outside edit. The message "the next save writes over them" is also false for the files of a left-out part.
(2) Esc stops an export of one file at once (the listener of the event escape in runtime/lua/paw/export.tl, total < 2). An export of many files asks. A Vim user types Esc before the colon: three renders were lost. Item 4 of TASK-948 asks the same for all exports.
(3) Esc and the colon in one burst arrive as one Alt key (Joiner::after_escape in crates/paw-tui/src/keys.rs). unmapped() in runtime/lua/paw/keymap.tl says "not mapped in normal mode", and the rest of the command runs as normal keys: it armed a part and added a part.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A key other than y and n (Esc too) closes the file-changed question and accepts nothing: the next :w refuses, and names the files, :wa! and :e!
- [x] #2 n keeps the version of paw as today, and the message is true for the files of a left-out part
- [x] #3 Esc in an export of one file asks before it stops, and :export.cancel stops at once
- [x] #4 An Alt key with no mapping in normal mode acts as Esc and then the key: Esc, colon and a command in one burst run the command; a mapped Alt key works as before
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [x] #1 Each acceptance criterion is met, and the notes give its evidence
- [x] #2 Tests: each change of behavior has a test (real keys for a UX change); tests are sealed and do not depend on time; prune-tests is applied
- [x] #3 Checks pass: clippy 0 warnings, tlcheck, luacheck, fmtcheck, testlint, layers, apidoc check, Vale 0 alerts on changed Markdown
- [x] #4 Docs: each page the change made untrue is fixed; the notes give the stale-docs search; generated files are generated, not edited
- [x] #5 Architecture: a contract change is in the architecture documentation; a design change has a proposed ADR
- [x] #6 Report: it starts with Changes for the orchestrator (file, place, exact edit), then commits, evidence, tests to run after the build, before and after screens for a UX change, owner questions
- [x] #7 Hygiene: no ticket ids or backlog paths in tracked files; commit trailer; no process left running; paw-gui not touched
- [x] #8 Orchestrator: merged on main; affected tests and the full suite pass; the changes for the orchestrator are applied
<!-- DOD:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Merged on main (2026-12-23). Merge checks, the full Lua suite, 1879 Rust tests and nix flake check pass. The plugin suite has only the 7 failures that main had. Criterion 1 with a limit: a changed file that the project no longer uses does not stop the save, it moves to unused/ (TASK-1017).
<!-- SECTION:NOTES:END -->

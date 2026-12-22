---
id: TASK-997
title: 'Keys typed fast after : go to the prompt, never to the song'
status: Done
assignee: []
created_date: '2026-12-22T01:35:00Z'
updated_date: '2026-12-22T10:24:00Z'
labels:
  - bug
  - agent:builder
  - ux
milestone: m-25
dependencies: []
priority: high
ordinal: 1269000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
On main (e0c41ba) too. A burst of ':log dump<CR>' or a second ':set termpalette!<CR>' can lose its order: the prompt opens and stays empty, and the letters after ':' run as keys of normal mode (the cursor of the song moved). A letter such as x or d then edits the song. Found by crates/paw-tui/tests/screen.rs: log_dump_writes_the_detail_that_the_file_left_out and a_terminal_that_does_not_say_its_colours_... hang for 5 minutes in most runs under load. It blocks the merge of wave 6.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Keys that arrive in one burst, or split at any byte, act in the order typed: a test over each place of the split, for ':', '/', and a key that opens a float
- [ ] #2 The two screen tests pass 20 times in a row under load
- [ ] #3 The cause is named with file and line, and each other key that opens a prompt or a float has the same guarantee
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
On main in merge ee01f94dc06d31 (2026-12-22), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

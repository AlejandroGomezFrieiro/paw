---
id: TASK-417
title: >-
  Keymap: a prompt opened from insert mode keeps the insert (one undo step, no
  insert-end)
status: Done
assignee: []
created_date: '2026-11-29T09:03:00Z'
updated_date: '2026-11-30T14:38:00Z'
labels:
  - agent:builder
  - ux
milestone: m-15
dependencies: []
priority: low
ordinal: 703000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found by TASK-283: opening the command line from insert mode changes the mode to c, which closes the insert undo step and fires the view's insert-end handler. A generic keymap rule 'a prompt opened from insert mode keeps the insert' would let the rack name prompt (and others) use the real line editor with cursor keys. Every view that ends its insert on old == 'i' must follow the rule.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A prompt opened from insert mode (the command line, a name prompt) keeps the insert: the mode goes to the prompt and back to insert, with no insert-end event and with one undo step for the whole insert. Evidence: a real-key test with u, in a view that ends its insert on old == 'i'
- [ ] #2 Each view that ends its insert on old == 'i' follows the rule (a git grep lists them in the report). Evidence: the tests of each view pass
- [ ] #3 The rack name prompt of the devices view uses the real line editor with cursor keys. Evidence: a real-key test
- [ ] #4 Docs: the modes reference and the keys pages tell the rule. The stale-docs search is in the report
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
2026-11-30: a builder takes it on branch task-417-prompt-keeps-insert.

2026-11-30 report: mode.changed has an insert field (begin, end, hold, resume); nine handlers moved to it; the rack prompt uses the line editor; Esc in the prompt cancels only the prompt. Full suite 200. ADR 0088 proposed. Orchestrator decision: a prompt with no mode option also returns to insert. Opus review runs.

2026-11-30 review: send back. The insert-held flag is global, not per seat: with two seats, one seat's keys join or end the other's insert and break its one undo step. Soft: a prompt from a prompt ends the insert; a double message of the rack insert; a roll prompt test. The builder fixes it.

2026-11-30 fix report: insert state per seat (two-seat test fails on the old code); a prompt over a prompt keeps the insert; the rack message once; full suite 201/201. Merge checks run.

On main in merge f163c8d9e808 (2026-11-30), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

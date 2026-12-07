---
id: TASK-642
title: The operator state and the built-in operators on built-in objects in Rust
status: Done
assignee: []
created_date: '2026-12-06T07:58:00Z'
updated_date: '2026-12-07T06:13:00Z'
labels:
  - agent:builder
milestone: m-23
dependencies:
  - TASK-638
  - TASK-640
priority: high
ordinal: 910000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
D2c of the plan of TASK-617 (ADR 0127, Rust draws and Lua describes). Size L. Read architecture/decisions/0127-rust-draws-and-lua-describes.md and the plan in TASK-617's notes. Guards are count tests with D0 (T.input, paw.api.kernel_calls); a bench row is an extra check, never time in a test.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 `d c y x p` and the other built-in operators on clips, notes and ranges in Rust. A Lua operator or text object runs one time with the region. One undo step and one message a command.
- [ ] #2 Guard: `dd` on a clip: 0 `key` calls; an extension operator: 1 call; real keys: `u` restores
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
12-06 triage: take TASK-355 (each action declares how it joins dot repeat and undo) into this ticket, with TASK-641.

From the review of TASK-639 and TASK-640: in the arrange view `]z` runs the eager `]` (the pan, role second+) and the keymap takes it back with an undo when `z` comes (an edit and its undo for a key that only changes the view). Decided: `]` waits for the next key only when a longer binding exists in the current scope (Vim timeout). Guard: `]z` with no listener gives 0 change events. Also: a Rust operator that moves the things of a selection set updates their refs in the kernel's set.

From the merge of the Rust selection (ADR 0132): a Rust operator that moves the things of a set must update their refs, as paw.selection.update does for the points of a lane.

Merged as a part (12-07 batch): operator state in the kernel, d and y on parts in Rust, Joins. The rest moved: TASK-685 (p x c, char regions), TASK-686 (the roll), TASK-684 (the [ ] keys, owner question).
<!-- SECTION:NOTES:END -->

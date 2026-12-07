---
id: TASK-681
title: Scroll and zoom as Rust actions
status: Done
assignee: []
created_date: '2026-12-07T01:11:00Z'
updated_date: '2026-12-07T12:11:00Z'
labels:
  - agent:builder
milestone: m-23
dependencies:
  - TASK-640
ordinal: 949000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the merge of the Rust keymap: the kernel runs the motions j k gg G w b, but zl, zh and the zoom keys still call Lua's key. Zoom is the option paw.opt.zoom in Lua; the vertical zoom is in ViewStates now (ADR 0137). Make the scroll and zoom keys Rust actions of the plain arrange view.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 T.input of zl zh and the zoom keys in the arrange view: 0 key calls (tests/kernel_calls.lua)
- [ ] #2 Real keys: the view scrolls and zooms as before (the existing tests pass unchanged)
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
12-07: built (ADR 0145 proposed: horizontal zoom per seat in the kernel); under review.

12-07: review round done (d910b47): the kernel zoom gives option.changed to listeners. Ready to merge after the 626+684 batch.

On main in merge 4a83ec5eaf0bd (2026-12-07), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

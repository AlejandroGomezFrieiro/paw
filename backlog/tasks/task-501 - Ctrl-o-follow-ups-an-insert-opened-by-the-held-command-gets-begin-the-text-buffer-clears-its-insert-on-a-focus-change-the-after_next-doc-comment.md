---
id: TASK-501
title: >-
  Ctrl-o follow-ups: an insert opened by the held command gets begin, the text
  buffer clears its insert on a focus change, the after_next doc comment
status: To Do
assignee: []
created_date: '2026-11-30T16:14:00Z'
updated_date: '2026-11-30T16:28:00Z'
labels:
  - agent:worker
  - bug
milestone: m-18
dependencies: []
priority: low
ordinal: 769000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
After the Ctrl-o change (ADR 0088 amendment). 1) Ctrl-o then i or I opens a new insert while insert_held is true, so it gets the edge resume, not begin; handlers that wait for begin (the piano roll how_next in M.start) may not run. Decide: the held insert ends and the new one begins, and test it with real keys in the roll and the arrange view. 2) runtime/lua/paw/textbuf.tl: when the focus changes during the command, the keymap ends the insert but the buffer keeps ins and its grabber; clear them, with a test. 3) keymap.tl: the doc comment of after_next says insert mode uses it for Ctrl-o; it is insert_once now.
<!-- SECTION:DESCRIPTION:END -->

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

2026-11-30: stopped; follow-ups wait until the focus milestones are done (owner).
<!-- SECTION:NOTES:END -->

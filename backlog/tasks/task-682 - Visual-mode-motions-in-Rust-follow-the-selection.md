---
id: TASK-682
title: Visual mode motions in Rust follow the selection
status: Done
assignee: []
created_date: '2026-12-07T01:11:00Z'
updated_date: '2026-12-07T16:51:00Z'
labels:
  - agent:builder
milestone: m-23
dependencies:
  - TASK-640
  - TASK-638
ordinal: 950000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the merges of the Rust keymap and the Rust selection: the kernel takes keys only in normal mode, so v j j still calls key once per key. When the kernel takes visual keys, a motion calls Selections::follow in the same turn.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 T.input('vjj') in the arrange view: 0 key calls, and the selection covers the rows of the motion
- [ ] #2 One turn with many keys (T.input with one_turn) gives the same selection as the keys one by one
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
12-07: built (a26718e; ADR 0150 proposed: the kernel keeps the mode); under review.

12-07 review: merge, no hard findings; short round (a third run through Lua in the table, an enum for insert, __newindex on keymap.mode, ADR text).

On main in merge f1131c4fb9c8b (2026-12-07), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

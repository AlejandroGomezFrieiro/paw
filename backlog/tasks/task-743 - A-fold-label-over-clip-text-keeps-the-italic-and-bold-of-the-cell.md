---
id: TASK-743
title: A fold label over clip text keeps the italic and bold of the cell
status: Done
assignee: []
created_date: '2026-12-09T07:16:00Z'
updated_date: '2026-12-17T15:01:00Z'
labels:
  - agent:worker
  - terminal-first
milestone: m-25
dependencies: []
priority: medium
ordinal: 725
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From TASK-702 step 4. In the Lua arrange render, a fold label drawn over clip text keeps the italic and bold attributes of the cell under it. The kernel painter does not do this. It goes with the Lua render in TASK-702 step 5, so fix it only if step 5 is late.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A fold label over a clip name shows plain text in the Lua render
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
2026-12-17: still valid: the Lua arrange render stays until TASK-772 (ADR 0163).

Reviewed: the block fold filled with a style that keeps the cell attributes; now blank() in arrange.tl and canvas.plain in the kernel painter folds.rs (the kernel had the same fault). Golden block_fold.txt blessed (one stale bold). Test in tests/folds.lua fails on the old code.

Merged (c6cd1a7).
<!-- SECTION:NOTES:END -->

---
id: TASK-756
title: Dot repeats an operator of visual mode, as in Vim
status: Done
assignee: []
created_date: '2026-12-10T09:23:00Z'
updated_date: '2026-12-14T03:38:00Z'
labels:
  - agent:worker
  - terminal-first
milestone: m-25
dependencies: []
priority: high
ordinal: 550
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Owner decision 2026-12-10: '.' repeats a visual operator. As in Vim, the repeat acts on a range of the same size from the cursor (the same count of parts for V, the same span of time and parts for v). Today neither Lua nor the kernel keeps a change after a visual operator: TASK-755 made the kernel match Lua. Both must keep the change in one place (the kernel), with one rule.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 After Vjd, '.' deletes the same count of parts from the cursor; after vjd, the same span of time and parts; after a visual y, '.' does nothing
- [ ] #2 The kernel and Lua give the same project, registers and undo steps (a parity row), and the repeat is one undo step
- [ ] #3 The page of the keys and :help tell what '.' does after a visual operator
- [ ] #4 Exercise a remapped operator, a count, Esc and repeat after undo. A canceled operation must not replace the previous repeat.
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
12-14: merged (review round: kernel only store; master-row bug in visual motions fixed; merge check all passed). y keeps the earlier change, as in Vim. 08-concepts paragraph applied. Rust replay: TASK-801.
<!-- SECTION:NOTES:END -->

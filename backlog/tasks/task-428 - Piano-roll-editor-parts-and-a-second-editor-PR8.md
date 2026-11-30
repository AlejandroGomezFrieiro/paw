---
id: TASK-428
title: Piano roll editor parts and a second editor (PR8)
status: Done
assignee: []
created_date: '2026-11-29T11:39:00Z'
updated_date: '2026-11-30T21:28:00Z'
labels:
  - agent:builder
  - ux
  - bundle
milestone: m-10
dependencies:
  - TASK-423
  - TASK-177
priority: high
ordinal: 521000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Bundle PR8 of the piano roll design (backlog/docs/designs/piano-roll.md, part 18 "The parts of the editor, and a second editor"; the owner approved the design and its recommendations on 2026-11-29). Bundle PR8. Milestone m-10. Label `agent:builder`. Size L. Waits for B7 (TASK-177) and PR3. Read the design first: its golden screens are the targets, blessed in tests/roll_ux.lua with a real-key test beside each.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The parts of "A second editor of the same clip kind" as modules with Teal records.
- [ ] #2 `\v`, two windows on one subject, `paw.opt.editor_follow`.
- [ ] #3 The event list is an editor of `midi` by `paw.editor.define`.
- [ ] #4 The drum grid shows a velocity lane from the lane host.
- [ ] #5 Golden screen `second-editor-120`.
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
2026-11-30: builder started (slot of TASK-502). PR7 (TASK-427) and TASK-450 wait: same piano roll files.

2026-11-30: reported; ADR 0096 proposed. Decided: E replaces the roll in its window; a click follows on the next key; the selection shared between editor windows goes to the TASK-500 design. In review.

2026-11-30: review: merge, with four fixes first (follow cost on an empty cell, cut columns at 80, undo checks). Sent back.

2026-11-30: review fixes done (follow skips an unmoved cursor; columns as wide as their widest value, Length left out when narrow and shown by K; undo checks). Merges with the full suite.

On main in merge b44a9c8d08c0 (2026-11-30), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

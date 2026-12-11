---
id: TASK-766
title: Give arrange, piano roll and mixer a clear visual hierarchy
status: To Do
assignee: []
created_date: '2026-12-11T21:28:00Z'
updated_date: '2026-12-11T21:41:00Z'
labels:
  - agent:builder
  - terminal-first
  - ux
milestone: m-25
dependencies: []
references:
  - architecture/decisions/0129-the-terminal-gives-the-colours-by-default.md
  - docs/reference/key-rule.md
  - tests/kernel_calls.lua
priority: medium
ordinal: 875
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Make the cursor, selection, beat, recording state and active split distinct without adding permanent chrome. Keep the terminal palette and custom themes. Review real music, not empty screens.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Review before and after terminal captures of the same dense song at 80 by 24 and 187 by 56. Include light, dark, 16 color and no color output. Record the review decisions.
- [ ] #2 Keep labels aligned with wide and combining characters. Show focus, mute, solo, clipping, record and selection without color alone. Preserve cursor and warning visibility in crowded splits.
- [ ] #3 Use real keys to verify focus, pending count and operator, K, ?, Esc and resize. Remove stale hints. Retain a clear path to help with remapped keys.
- [ ] #4 Compare changed cells and bytes for movement and playback. No idle animation or full screen repaint for a local highlight.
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

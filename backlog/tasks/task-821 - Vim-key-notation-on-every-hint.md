---
id: TASK-821
title: Vim key notation on every hint
status: In Progress
assignee: []
created_date: '2026-12-14T22:13:00Z'
updated_date: '2026-12-15T06:14:00Z'
labels:
  - agent:builder
  - ui
milestone: m-25
dependencies: []
priority: medium
ordinal: 1076000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
keymap.human and the key bar show Ctrl-u, Bksp, Enter and Space Space beside <A-k>. Show Vim notation everywhere on screen (<C-w>p, <Space>mm, <BS>, <C-u>, <CR>), once per hint; a remapped key shows its new key. About 50 callers and about 240 test strings change. The owner decided Vim notation on screen too (12-13). Rest of AC9 of the visual hierarchy ticket.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Every hint and message uses Vim notation, proved by golden screens
- [ ] #2 A pending 3d shows once and the key bar lists the motions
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

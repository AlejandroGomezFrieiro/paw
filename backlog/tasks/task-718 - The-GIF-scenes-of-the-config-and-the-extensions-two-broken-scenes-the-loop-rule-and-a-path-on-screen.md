---
id: TASK-718
title: >-
  The GIF scenes of the config and the extensions: two broken scenes, the loop
  rule, and a path on screen
status: Done
assignee: []
created_date: '2026-12-08T12:28:00Z'
updated_date: '2026-12-08T15:00:00Z'
labels:
  - agent:worker
milestone: m-24
dependencies: []
ordinal: 986000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the remake of the GIFs on 12-08 (check table: .orchestrator/reports/gifs-2026-12-08-check.md). Hard: tui-config, the chapter 'Space tS, the new key, adds a part' adds no part (the status says the cursor is not on a clip lane), and the last u undoes the setup to an empty project; tui-tutor, the last chapter types g s and gets 'Space g is not mapped'. Loop rule broken (the last frame is not the start state): articulations, doctor, drums, mixdiag, musicops, notation, pattern, rpp, sampler, sections, score. A path on screen: tui-rpp shows the absolute path of the worktree in the status line, tui-sampler a temp path in the picker. Soft: two captions overlap in mixdiag at 3.5 s. First find whether tui-config shows a bug of paw (a key from the config that no longer adds a part): if so, fix paw or file the bug, and say which.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Each scene of the check table records with each chapter showing what its caption names, and its last frame shows its first state
- [ ] #2 No GIF shows a path of the machine
- [ ] #3 If a scene showed a bug of paw, the bug has a fix with a test or a ticket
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
12-08: tui-config shows no bug of paw: the arrange view's own <leader>tS (lane.strip toggle) wins over a global paw.keymap.set; the scene now maps <leader>tn. tutor, loop rule of 10 extension scenes, rpp path (~/song.rpp, with a test) fixed in 053e31f. The sampler picker still showed a temp path: sent back.

On main in merge 3f7b878926869 (2026-12-08), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

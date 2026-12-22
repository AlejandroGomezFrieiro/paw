---
id: TASK-975
title: >-
  Make the GIFs again after wave 3: doctor, rpp, arrange, sections and the
  status cursor
status: To Do
assignee: []
created_date: '2026-12-21T03:27:00Z'
updated_date: '2026-12-22T10:27:00Z'
labels:
  - agent:worker
  - gifs
  - docs
milestone: m-25
dependencies: []
priority: medium
ordinal: 1247000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Wave 3 changed screens that GIFs show. Make them again with the rig of docs/images/make (nix run .#gifs, skill paw-gifs) and read each frame.
1. tui-doctor (extensions/doctor/images): the Dropouts row says 'skip, not measured' on the null backend; the doctor opens no device.
2. tui-rpp (extensions/interop/images): the losses are in the quickfix list now, not a page that the next key closes.
3. tui-arrange (docs/images): the old message 'undid Move clips later' is gone; undo names the change. Do this after the owner accepts the undo names of the work in progress, or make the scene not show the undo message.
4. tui-sections (extensions/sections/images): sections lengths count the bars of their meter.
5. The GIFs that show the status line cursor ('cur'): the status line shows the cursor of the view that has focus. List them with git grep in docs/images/make and the extension scenes.
tui-pianoroll waits for the work in progress of undo names and notation step keys, and is not in this ticket. Each scene asserts the result it shows.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The five GIFs are made again, and the alt text and the caption of each page tell what the new frames show
- [ ] #2 Each scene fails when its result is not on the screen
- [ ] #3 git grep finds no page that tells the old message or the old page of losses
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
2026-12-22, waves 6 and 7 are on main. Add tui-rpp, tui-tour, tui-pianoroll and docs cast-basics.cast to the list: plans, undo names, the sampler rows and the save messages changed. The work can start.
<!-- SECTION:NOTES:END -->

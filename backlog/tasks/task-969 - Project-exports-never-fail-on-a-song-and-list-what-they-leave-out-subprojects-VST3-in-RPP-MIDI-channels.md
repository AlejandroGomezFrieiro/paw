---
id: TASK-969
title: >-
  Project exports never fail on a song and list what they leave out:
  subprojects, VST3 in RPP, MIDI channels
status: Done
assignee: []
created_date: '2026-12-20T19:17:00Z'
updated_date: '2026-12-21T03:28:00Z'
labels:
  - agent:builder
  - interop
  - render
milestone: m-25
dependencies: []
priority: high
ordinal: 1241000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Fixes of the second symphonic review (the second symphonic review, sections 2.8 and 4; the problem number in brackets) and of review-4. The theme: a project export never fails on a song, and lists each thing that it leaves out, in a list that stays.
1. [S2-3] A subproject no longer stops RPP and DAWproject exports (`could not write …rpp: Toll is not a MIDI clip: it plays no notes`, the same words as last month). Write a subproject as its rendered audio (the kept result of a derived lane) or as its MIDI, and say which in the list of losses.
2. [S2-4] RPP keeps VST3 instruments and effects (the Drums track of the RPP had no FXCHAIN) and the CLAP and LV2 plugins that REAPER can load, or lists each one that it leaves out. Step 12 of backlog/docs/designs/silent-renders.md.
3. TASK-958 (step 11 of the same design, ADR 0229): each writer lists what it leaves out in the quickfix list (paw.formats.Loss), sorted, with addresses. The list stays: it is in :copen and :messages, not a float that the next key closes ([S2 2.7]: the RPP and DAWproject lists close on the next key).
4. [S2-13] The MIDI export: one channel for each part (drums on channel 10), the key at the start of the song, the sections and marks as markers, and a list of what it leaves out (audio parts, devices). The keyswitch notes of articulations are TASK-967 step 1: take its code when it merges, or agree with it by the orchestrator; do not write a second way.
Area: extensions/interop (RPP, DAWproject, MIDI writers), paw.formats, the quickfix list of losses, the nest (subproject) render for export.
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
On main in merge 3129bd713344f2 (2026-12-21), set Done by tools/board-sync.sh.

Follow-ups: tui-rpp GIF in TASK-975; subproject blocks in the batch and shorter loss reasons in TASK-973.
<!-- SECTION:NOTES:END -->

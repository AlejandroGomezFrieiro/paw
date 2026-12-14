---
id: TASK-782
title: >-
  Colour depth: a 16-colour output, NO_COLOR, and part colours that stay apart
  at 256 colours
status: Done
assignee: []
created_date: '2026-12-13T15:40:00Z'
updated_date: '2026-12-14T18:13:00Z'
labels:
  - agent:builder
  - ux
  - terminal
milestone: m-25
dependencies: []
priority: medium
ordinal: 1037000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the UI review of 12-13 (.orchestrator/reports/UI-REVIEW.md). paw writes only 256-colour or 24-bit codes (runtime/lua/paw/draw.tl, crates/paw-tui/src/terminal.rs) and ignores NO_COLOR, so with colour off the cursor and the selection have almost no cue. At 256 colours the part colours collapse (Pad, Lead and Vox all become #5f5f87). The tints of theme.tl stay 24-bit mixes under termpalette (ADR 0129 item 4).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 termcolors takes 16; a golden frame at 16 colours shows focus, cursor, selection, switches and record state each with a different look
- [x] #2 NO_COLOR gives attributes only (bold, underline, reverse); a golden frame shows the same five states apart
- [x] #3 The 12 part colours give 12 different colours at 256 colours (nearest colour by perception)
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
12-14 review: send back one round (16-colour fg==bg on off switches and rails; memo for nearest at 256; grid_image depth; Linux console bright bg; ADR notes).

12-14 merged after a review round: kernel owns colour depth (colour_depth.rs; 24bit, 256, 16, none); NO_COLOR gives none in auto; Oklab nearest, cached (palette toggle 41k searches to 119); text never on its own colour; part colours apart at 256; cues on state groups; TERM=linux backgrounds 0-7. ADR 0173 accepted. termcolors no longer takes 24bit/truecolor.
<!-- SECTION:NOTES:END -->

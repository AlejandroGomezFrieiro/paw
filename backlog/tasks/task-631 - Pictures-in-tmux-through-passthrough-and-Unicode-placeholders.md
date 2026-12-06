---
id: TASK-631
title: Pictures in tmux through passthrough and Unicode placeholders
status: To Do
assignee: []
created_date: '2026-12-05T22:29:00Z'
updated_date: '2026-12-06T09:15:00Z'
labels:
  - agent:builder
milestone: m-18
dependencies: []
references:
  - https://github.com/zenbu-labs/terminal-browser/tree/main/pixel
priority: medium
ordinal: 899000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
In tmux, paw draws its pictures (notation, the vocal editor) in cells, because tmux does not pass images through (docs/reference/pictures.md). Another terminal library (PixelGUI, MIT) shows that images work in tmux when:
- each escape chunk is wrapped in the tmux passthrough (`ESC P tmux;` with each ESC doubled, then `ESC \`), and the user has `allow-passthrough on`;
- images are placed with Unicode placeholders (`U=1`, the character U+10EEEE with row and column diacritics, image id in the foreground colour), because direct placements do not follow tmux panes;
- deletes are scoped to the ids of paw (`d=I`), not `d=A`, which deletes the images of other panes.

Placeholders do not stack images over images, so under tmux the moving layer (cursor, playhead) goes into the pieces, as paw does for WezTerm. Keep direct placements in all other terminals (WezTerm does not draw placeholders).

The probe under tmux must find out whether passthrough works (the kitty `a=q` query through the wrapper), and fall back to cells when it does not, with a message that names `allow-passthrough`.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 In tmux with allow-passthrough on, notation shows as pictures, and the bytes written are checked in a test
- [ ] #2 In tmux without passthrough, paw draws cells and tells the user how to turn on passthrough
- [ ] #3 Images of paw in one tmux pane do not delete the images of another pane
- [ ] #4 docs/reference/pictures.md tells the new behavior in tmux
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
12-06 triage: moved to m-18 (polish, not a release blocker).
<!-- SECTION:NOTES:END -->

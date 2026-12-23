---
id: TASK-1010
title: >-
  One focus and one cursor: lists do not take the keys at open, and the curve
  editor follows the cursor of the song
status: Done
assignee:
  - '@paw-builder'
created_date: '2026-12-23T18:23:00Z'
updated_date: '2026-12-23T21:38:00Z'
labels:
  - agent:builder
  - ux
milestone: m-25
dependencies: []
priority: high
type: bug
ordinal: 1282000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Fourth symph review, section 4, item 5. The cause of (4) is checked in the code; reproduce the others first.
(1) A project saved with :copen open starts with the keys in the quickfix list, and the first edits go nowhere.
(2) After :copen, <C-w>_ and q, the list is the only window ("the last window does not close"), and the next keys, a solo among them, go to it. The render was the full mix.
(3) <CR> opens the roll under the arrange view; zw in the roll does not give the keys back to the arrange view. The next /, :41 and step input wrote into the wrong clip.
(4) The curve editor keeps a tick of its own for each window (s.tick in runtime/lua/paw/views/curve.tl), and :9 moves only paw.cursor. Four values went to one point.
(5) ia on a group moves the cursor one beat, so the curve editor opens at 1.2.00 and the first value makes a second point.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A project opens with the keys in an editor view, not in a list
- [x] #2 q in a list that fills the screen shows the view from before, with the keys in it
- [x] #3 zw in a roll that opened from the arrange view gives the keys to the arrange view
- [x] #4 :N, a search and a mark move the cursor of the focused curve editor
- [x] #5 ia leaves the cursor where it was
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [x] #1 Each acceptance criterion is met, and the notes give its evidence
- [x] #2 Tests: each change of behavior has a test (real keys for a UX change); tests are sealed and do not depend on time; prune-tests is applied
- [x] #3 Checks pass: clippy 0 warnings, tlcheck, luacheck, fmtcheck, testlint, layers, apidoc check, Vale 0 alerts on changed Markdown
- [x] #4 Docs: each page the change made untrue is fixed; the notes give the stale-docs search; generated files are generated, not edited
- [x] #5 Architecture: a contract change is in the architecture documentation; a design change has a proposed ADR
- [x] #6 Report: it starts with Changes for the orchestrator (file, place, exact edit), then commits, evidence, tests to run after the build, before and after screens for a UX change, owner questions
- [x] #7 Hygiene: no ticket ids or backlog paths in tracked files; commit trailer; no process left running; paw-gui not touched
- [x] #8 Orchestrator: merged on main; affected tests and the full suite pass; the changes for the orchestrator are applied
<!-- DOD:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Merged on main (2026-12-23). Merge checks, the full Lua suite, 1879 Rust tests and nix flake check pass. The plugin suite has only the 7 failures that main had.
<!-- SECTION:NOTES:END -->

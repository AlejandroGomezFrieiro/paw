---
id: TASK-766
title: Give arrange, piano roll and mixer a clear visual hierarchy
status: Done
assignee: []
created_date: '2026-12-11T21:28:00Z'
updated_date: '2026-12-15T01:01:00Z'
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
- [x] #1 Review before and after terminal captures of the same dense song at 80 by 24 and 187 by 56. Include light, dark, 16 color and no color output. Record the review decisions.
- [ ] #2 Keep labels aligned with wide and combining characters. Show focus, mute, solo, clipping, record and selection without color alone. Preserve cursor and warning visibility in crowded splits.
- [ ] #3 Use real keys to verify focus, pending count and operator, K, ?, Esc and resize. Remove stale hints. Retain a clear path to help with remapped keys.
- [x] #4 Compare changed cells and bytes for movement and playback. No idle animation or full screen repaint for a local highlight.
- [x] #5 Part headers show off switches and default values only on the cursor row; a golden frame of a dense song at 187x56 proves it
- [x] #6 Clips of muted and solo-silenced parts use a dimmed style; real keys M, s and u prove it
- [x] #7 While recording the mode pill reads REC on red and the playhead is red; changed cells per playback frame do not grow
- [x] #8 One focus rule for all windows: one amber title on the focused window, a hollow cursor in the others
- [ ] #9 Every hint and message uses Vim key notation, once; a pending 3d shows once and the key bar lists the motions
- [x] #10 A combining mark stays in its cell (Café draws as Café)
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
12-13 UI review (.orchestrator/reports/UI-REVIEW.md, captures kept in the task-ui-review worktree as the before set). Owner decisions 12-13: (1) off switches M S R I, pan C, 0 dB, in only on the cursor row; lit ones on every row; (2) dim the clips of muted and solo-silenced parts (about 60 % toward the background); (3) a red REC mode pill and a red playhead while recording, no blink; (4) key notation: VIM NOTATION EVERYWHERE, on screen too (<C-w>p, <Space>mm), against the review's advice; one notation in all hints, and a remapped key shows its new key; (6) a quieter piano keyboard in a dark theme.

12-13 owner tried the browser prototype of the arrange view polish and approved it. Reference: .orchestrator/prototypes/arrange-polish.html (press \ to compare with main): quiet headers, dimmed silent clips, red REC pill and playhead, ▼ in the ruler, one focus rule, grouped ? sheet with search, messages that name the part, clip and value in Vim notation, 3d shown once with motions in the key bar, 'no audio'. Match its behaviour; paw's own palette and exact layout win where they differ.

12-13 from TASK-787: put REC into paw.statusline.mode_name (it returns the name and the short name; the mode component and Modal.name read it).

12-14 (788 review): keybar.tl M.show renders <C-u> as Ctrl-u and <BS> as Bksp; the Vim-notation change must update tests/roll_grab.lua:157 (the key bar line).

12-14 from TASK-785: the focus colour item moves here. The review wants an inner view (Inspector) to count as part of its panel: the Devices title amber, the Inspector bar in a new sel style (theme.tl). From TASK-782: use cue in theme.tl for a state that needs a mark with no colour; paw.draw.depth() gives the depth; the arrange view has no focus mark of its own. The window's meter (paw-gui, paused) still draws linear levels.

12-14 from TASK-782 round 2: at 16 colours a faint gray on a gray strip now takes the nearest other colour, which is blue (off switches MSRI, labels, -inf, fader rails). Off must read dim: when the source colour is a gray, take the nearest other gray (0, 8, 7, 15), not a hue; or give those groups a cue.

12-15 merged as a checkpoint after a review round and a stale golden (two_windows: the lower window has the keys after :split). Done: AC 1, 4 (cells), 5, 6, 7, 8 (arrange view), 10. Open in follow-ups: AC9 TASK-821, AC3 TASK-822, AC2 TASK-823 (with stacked combining marks), rest of AC8 TASK-824, bytes of AC4 TASK-825. Owner points decided as the builder recommended: Song amber only when the tab is shared; group head and master hide 0.0 off the cursor row.

12-15 PO: open ACs and their carriers: AC2 TASK-823 (grays, stacked marks) and TASK-824 (hollow cursor in roll and mixer); AC3 TASK-822; AC9 TASK-821. The ticket stays Done as a checkpoint.
<!-- SECTION:NOTES:END -->

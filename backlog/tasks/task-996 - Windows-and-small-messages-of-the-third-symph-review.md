---
id: TASK-996
title: >-
  Windows, focus and small messages: the third symph review and what is left of
  903, 911, 916 and 941
status: To Do
assignee: []
created_date: '2026-12-22T00:01:00Z'
updated_date: '2026-12-23T18:23:00Z'
labels:
  - bug
  - agent:worker
  - ux
milestone: m-25
dependencies: []
priority: medium
ordinal: 1268000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The steps are in the third symph review (2026-12-22), section 4, items 13, 18 and 19. The items of the sampler and of exports are in their own tickets.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 :only and <C-w>o give the window the whole screen from a saved layout with a narrow column
- [ ] #2 The list of <Space>mx closes with q
- [ ] #3 paw ctl list shows a paw that runs with --listen
- [ ] #4 K does not say sounds D1 for a note that the instrument does not play
- [ ] #5 Each other small message of item 19 is repaired, or the report says why not
- [ ] #6 The undo of Alt-j on two parts names the parts that moved, not their neighbour; the undo of gzh and of a removed point names the action
- [ ] #7 A paste that cuts a clip says so in its message, and its undo has the same name
- [ ] #8 Each small item of the fourth review in the notes is repaired, or the report says why not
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
2026-12-22, small leftovers from older tickets. Replay each one first; close it with its proof if it does not happen.
(a) from 903: a test with real keys that :t8 with the focus in the inspector, then i, acts on the arrange view.
(b) from 911: the list 'not carried over' in a split says only 'too small'; f then Enter in the inspector makes an undo step that changes nothing; 32l in insert mode of the arrange view does not move (still happens: i, then 32l, beat stays 0; the docs say that a count goes first); the chord picker names VI and VII where the docs say bVI and bVII. Its item 2 is done: WAV and MIDI both show a plan.
(c) from 916: with a roll in insert mode, :t2, <C-^> and :b arrange leave the focus in the roll in mode i. Decide by what Vim does, and make the mode plain on the screen.
(d) from 941: the status line labels the cursor and the playhead; Surge XT Effects from the arrange picker (real plugin); the one-row strip of mixdiag 'too small'.

Fourth symph review (2026-12-23): :only is repaired. AC 2 and AC 3 are still open: paw ctl list reads only the socket folder (live_sockets in crates/paw-proto/src/dirs.rs), so a --listen path elsewhere is not seen. The focus traps are in TASK-1010. More small items: ::messages is "not a command"; :part.group on one part says "all of them"; :sampler.part <name> leaves the name Sampler; gzh gives no count; a sampler Gain of -200 becomes -60 with no word; the status line shows 72 bpm at bar 33 where the tempo is 92; the first :w of a new project offers the start folder, not the folder that was opened; the buttons M S R I cut a long name on the cursor row; the quickfix list cuts its entries.
<!-- SECTION:NOTES:END -->

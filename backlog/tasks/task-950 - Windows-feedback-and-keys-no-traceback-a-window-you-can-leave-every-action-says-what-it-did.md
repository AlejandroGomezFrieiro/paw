---
id: TASK-950
title: >-
  Windows, feedback and keys: no traceback, a window you can leave, every action
  says what it did
status: To Do
assignee: []
created_date: '2026-12-19T13:46:00Z'
updated_date: '2026-12-22T07:24:00Z'
labels:
  - agent:builder
  - ui
  - bug
milestone: m-25
dependencies: []
priority: high
ordinal: 1222000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The repro of each item is in the third evaluation, review-3.md section 4 (the problem number in brackets).
1. [P7] In the piano roll <C-w>o, :b drums, then :b arrange gives 'attempt to index local win (a nil value) (layout.tl:2344)'; :b2 the same; :bd gives 'no buffer nil'.
2. [P8] Quit with paw://marks in the last window, start again: a traceback of textbuf.tl:735 over the screen, not in the log. A view that fails to restore gives one line and the arrange view. The freeze question 'Str Pad is frozen' showed again at that start with no edit.
3. [P13] Each action says what it did: gc over a motion (it bypassed two master devices with no word), <A-j> in arrange, \SH. After u the message is the undone step's name at once, never an old message or 'and 4 more warnings'.
4. [P12] A devices plan lists every lane and its points that the write deletes.
5. [P14] The first command typed about 20 s after a start is not lost (twice in five starts, no log line).
6. [P15] MODO BASS 2's window repaints after a click (the fix of the size loop did not do it; see TASK-947).
7. [P17] :enew opens an empty buffer as in Vim; :set of an extension option checks its type (musicops_arp_step=banana is taken); a relative :luafile path is read from the current folder as in Vim; the status line shows the cursor when stopped and the playhead while playing, each labelled (TASK-941 item 2); a small window says what it needs only where it cannot draw at all.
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
Symphonic review (second reviewer, the symphonic review (review.md of the eval folder symph), section 11 bugs and section 9 messages; [B n] is its bug number):
8. [B12] paw doctor recorded 4 s from the real microphone with no question. It asks first, and never touches a device with --audio null or in a test.
9. [B13] paw on a project folder that does not exist gives a Lua stack trace: make the project (as Vim opens a new buffer) or print one line.
10. [B16] Two paw instances share the default control socket: paw ctl answers from the other project. Each instance gets its own socket, and paw ctl says which one it talks to.
11. One meaning per key: 12<C-x> on a part set the part volume to -12 dB with no message; . after \a repeated an older <CR> toggle and deleted a note [B10]; ic is the clip in arrange and the chord in the roll; f in the inspector searches only the current device; /d2 in the roll cannot reach a pitch row; 7. in insert mode makes one note.
12. Messages: after A on a lane the message shows the old value; 'High cut … 5000 kHz' must name the unit in the prompt; the RPP list of what was not carried over goes into :messages and the problems list, not only a pager the next key closes; :help clip.resize has an entry; [B14] :clip.resize 16 makes a 5-beat clip.

Design done and accepted 2026-12-19: backlog/docs/designs/feedback-and-keys.md. Build tickets come from part 5 of the page when the owner says go.

Item 6 (MODO repaint) is built in TASK-967 (wave 3). Items 1-5 and 7 were built in waves 1 and 2 (955, 959); review-4 checks them.

After wave 3: item 6 (the repaint of MODO BASS 2) was in TASK-967 step 4. Item 3 is partly done: TASK-964 made :volume, :pan, region plans and :s say what they did. Item 7 partly: TASK-941 (in progress) and TASK-964 (the status line shows the cursor of the view with focus). Left: items 1, 2, 4, 5 and the rest of 3 (gc over a motion, <A-j>, \SH, the message after u).

2026-12-22, replay on the newest build. Fixed: 7 (:enew), 10 (each paw has its own socket), and of 12 :help clip.resize and :clip.resize 16. Item 1: no traceback with the keys that were tried. Still open or not checked: 2 (restart with paw://marks), 3 (<A-j>, SH), 4 (TASK-957), 5 (first command lost; TASK-997 can be its cause: keys typed early), 8 (doctor and the microphone), 9 (a project folder that does not exist: the replay had no terminal, so it proves nothing), 11 and the rest of 12.
<!-- SECTION:NOTES:END -->

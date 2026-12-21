---
id: TASK-964
title: Questions and plans in one rule, the roll by bar, true messages
status: Done
assignee: []
created_date: '2026-12-20T18:45:00Z'
updated_date: '2026-12-21T03:21:00Z'
labels:
  - agent:builder
  - ux
  - keys
milestone: m-25
dependencies: []
priority: high
ordinal: 1236000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Fixes of the fourth review (review-4, section 4; the problem number in brackets). The theme: one rule for questions, and each message is true.
1. [R4-4] One rule for each question and plan (ADR 0235). A plan (the replace plan of `:w file.rpp`, the plan of paw://marks, a region plan, a devices plan) takes one key. Any other key closes the plan, says so, and then does its own work. A <CR> of a command that the user typed after the plan never confirms the plan: `:` closes an open plan first. The stop question of a stems export takes y or n with no <CR>, as each other question (no text prompt). Find each caller of a question or a plan, and give each kind a test with the real keys.
2. [R4-12] Late floats and late warnings. A picker that opens late (the Singer picker of `<Space>ut`, about 2 s) never takes a key that the user typed before it showed. `<Space>ut` from a help window says what it did, or refuses with a reason. A warning that comes after its action ended (the "still busy" warnings of an export) is a message of its own action, not "+3 warnings" on the next action of the user.
3. [R4-8] The piano roll by bar. `:33`, `33|` and `5|` move the cursor of the roll, and the status line shows the cursor of the view that has focus. The key line of step input names the keys that step input has (`c` is the note C there, not "chord"). `=` in step input sets the value of the next notes only, as in a score editor, and the change of the note just typed has its own key; say the key in the key line and the docs.
4. [R4-11, R4-13] Messages that are true. The length of a section counts the bars of its meter (`Bridge is 9 bars long` was 12 bars of 6/8; `5 bars and 1 beat` was 4 bars of 4/4). `:undo` in a text buffer (`:enew`, paw://marks) undoes the project, and `u` there says so; no loop. A region plan shows the start and the end that it changes. The conversion of sections to regions makes no second region of the same name (two `Outro`). `:recover` lists each copy once. The key line of the curve editor says how to close it. `:clip.resize 8 bars` reads bars. Find the cause of the state where the mode says `NORMAL·drums` and the window draws the arrange view (review-4, s29 in journal.md), and fix it if you find it.
5. TASK-963 is in this bundle: notation takes the keys of step input and `.` after its popover, the other `repeatable = false` keys of ADR 0241 point 2, and a new tui-pianoroll GIF.
Area: questions and plans (paw.ui.ask, plan floats, the command line), pickers, the piano roll and step input, notation, the sections extension messages, textbuf undo, the curve editor key line, :recover.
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
On main in merge b82ec85c1cb940 (2026-12-21), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

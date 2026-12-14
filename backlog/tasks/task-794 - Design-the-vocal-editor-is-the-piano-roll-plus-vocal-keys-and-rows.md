---
id: TASK-794
title: 'Design: the vocal editor is the piano roll plus vocal keys and rows'
status: Done
assignee: []
created_date: '2026-12-13T19:46:00Z'
updated_date: '2026-12-14T10:18:00Z'
labels:
  - agent:builder
  - design
  - utau
  - ux
milestone: m-25
dependencies:
  - TASK-788
priority: medium
ordinal: 1049000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Owner 12-13: the vocal editor must work as the piano roll, with the same base grammar, and add only what is vocal. Today it is a separate editor (extensions/utau/lua/utau/editor.lua, editor_keys.lua, about 1500 lines) that copies the roll's keys by hand and drifts (after TASK-786, i in the roll gives one step, in the vocal editor two). Design a generic way for an extension to extend the piano roll for a kind of part (core stays generic, AGENTS.md rule 5): label of a note (lyric), rows under the notes (phonemes, a curve), extra keys in the roll's keymap scoped to the part kind (c lyric, ~ vibrato, )e curves, r render, S singer), extra note fields, phrase states in the ruler; everything else (motions, operators, insert/grab/step variants of ADR 0170, visual, counts, .) comes from the roll. Lyrics must be language-neutral (owner 12-13: sing in English, Spanish, not only Japanese): a word over several notes (OpenUtau's + convention hidden), two vowels on one note (_), kana as one option. Reference prototype: .orchestrator/prototypes/utau-variations.html, variation A plus the lyric sheet of B as a command. Output: the design, a proposed ADR, the map of every vocal key today to roll-key or vocal-key, the migration in steps (one branch each), the tests to keep. Design only, no code.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Every key of the vocal editor today is mapped: same as the roll, a vocal addition, or dropped, with a reason
- [ ] #2 A proposed ADR for the roll's extension points (generic, used by the vocal kind; the drums grid stays its own view)
- [ ] #3 A plan of builder tickets with steps and the tests that prove the vocal editor keeps working with real keys
- [ ] #4 Language-neutral lyric entry is designed (word spans, _ joins, phonemizer per part and per note)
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
12-14: design done; ADR 0172 accepted with the owner's answers (c = change, ticks). Tickets: TASK-803     .

12-14: design done; ADR 0172 accepted with the owner's answers (c = change, ticks). Tickets: TASK-803 TASK-804 TASK-805 TASK-806 TASK-807 TASK-808.
<!-- SECTION:NOTES:END -->

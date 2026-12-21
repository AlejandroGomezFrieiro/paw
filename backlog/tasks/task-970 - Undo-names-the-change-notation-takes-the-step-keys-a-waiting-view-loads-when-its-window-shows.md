---
id: TASK-970
title: >-
  Undo names the change, notation takes the step keys, a waiting view loads when
  its window shows
status: Done
assignee: []
created_date: '2026-12-20T21:11:00Z'
updated_date: '2026-12-21T17:26:00Z'
labels:
  - agent:builder
  - ux
  - keys
milestone: m-25
dependencies: []
priority: high
ordinal: 1242000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
What TASK-964 left (part 8 of its report). Base this bundle on branch task-964-questions-roll, after its review.
1. [S2-15] Undo names the change, not the key: `undid Up a semitone` for a +12 move of 128 notes, `undid volume at`, `undid Up a step: the clip's notes a semitone, its gain or the volume a dB`. Cause: `undo_steps` in crates/paw-core/src/session/editing.rs prefers the key's label to the step words. Each undo names the step with its count and value (`undid move 128 notes up 12`). Change the test messages that this moves.
2. TASK-963: notation takes the keys of step input (`=` values that stay, digits as counts, ADR 0239 point 7, as TASK-964 changed them for the roll in ADR 0248), `paw.keymap.repeat_line` in its popover (ADR 0241), its doc/reference.md and key bar; the audit of the other `repeatable = false` keys that change the project (the list is in the TASK-964 report, part 8); a new tui-pianoroll GIF.
3. [S2 2.2] A hidden window never takes focus or keys: the waiting placeholder of an extension view (`mixdiag_strip`) is focusable, a 1-row dock is too small for it, so it never draws, never loads its extension, and `<C-w>k` enters it (a stray `needs 10×2` shows in the corner). The placeholder loads its extension when its window shows, also when the window is too small; `:e <view>` of a waiting extension still works (layout.tl 1459, 1488).
4. Not reproduced by TASK-964, try again with the repro of the reviews: the preview roll comes back with the focus at open (the layout restore gives the saved current window the keys); `"mP` with no selection then `<C-x>` does nothing and says nothing; `:controls.line` on a song part gives no message; `<Space>ut` from a help window adds a vocal part with no message; the state `NORMAL·drums` over the arrange view (review-4 s29).
Area: session undo step names, the notation extension, the layout of waiting views, the arrange and roll keys of item 4.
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
On main in merge 5056470a8a8546 (2026-12-21), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

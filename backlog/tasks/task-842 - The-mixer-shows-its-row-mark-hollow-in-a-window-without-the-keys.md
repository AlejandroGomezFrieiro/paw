---
id: TASK-842
title: The mixer shows its row mark hollow in a window without the keys
status: Done
assignee: []
created_date: '2026-12-15T21:31:00Z'
updated_date: '2026-12-16T00:14:00Z'
labels:
  - agent:builder
  - ui
milestone: m-25
dependencies: []
priority: medium
ordinal: 1097000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Owner 2026-12-13: one focus rule for all windows. The arrange view and the piano roll draw a hollow cursor in a window without the keys (paw.cursor_focus, Lua). The mixer draws no row mark there, so the user cannot see where the cursor of the mixer is. Add a hollow row mark to the mixer window: the mixer painter in the kernel (crates/paw-core/src/mixer/frame.rs, strip.rs, api/mixer.rs) takes the focus from the same rule, and runtime/lua/paw/views/mixer.tl and mixer_strip.tl pass it.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A real-key golden of the mixer beside the arrange view shows the mixer's row mark hollow without the keys and filled with them, and exactly one filled cursor on the screen
- [x] #2 The rule is the one of paw.cursor_focus, not a second copy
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
Report in: MixerWindow.row_mark (MixerRowMark line, mark, switch) from paw.cursor_focus; tests/focus_cursor.lua counts one filled cursor with the mixer beside the arrange view; mutation row_mark(true) fails it. Full suite 232/232 shuffled. Proposed ADR 0184 (amends 0157). In the merge queue.

Merged. ADR 0184 accepted; 08-concepts updated.
<!-- SECTION:NOTES:END -->

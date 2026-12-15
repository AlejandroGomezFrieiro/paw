---
id: TASK-807
title: The utau extension's own vocal editor is removed
status: Done
assignee: []
created_date: '2026-12-14T10:18:00Z'
updated_date: '2026-12-14T23:55:00Z'
labels:
  - agent:worker
  - utau
  - cleanup
milestone: m-25
dependencies:
  - TASK-806
priority: medium
ordinal: 1062000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Step 5 of 6. Vocal editor plan (ADR 0172, accepted 12-14). The design, the keys and the tests are in .orchestrator/reports/TASK-794.md part 6 and ADR 0172. Owner 12-14: c stays the change operator on a sung clip (lyrics on \w); a phoneme start moves in ticks (not ms).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The old editor files and their docs are gone; every vocal key test runs in the roll; :help has no stale page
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
From 806 (12-14): 806 already took editor off the kind and removed the arrange <CR> override; Enter, double click and insert u open the roll; :utau.edit opens the old editor. \S uses the singer picker in utau/editor.lua (picker:open): keep the picker when the editor goes. Stale: GIFs tui-utau and tui-utau-editor, extensions/utau/README.md lines about the old editor, images/make/tui-utau.sh 'Enter opens the vocal editor', docs/reference/keys.md, key-rule.md, extensions.md 'vocal editor' words. Also: a note that moves in time or pitch gets a new note_key, so its moved phoneme start is not sent until the next project change, with no message (utau/init.lua M.own, keep_own, sung_props): keep the offsets by note identity, or send them again when the phonemes arrive.

12-15 merged after a one-line fix by me (tests/api_internal.lua named the removed editor.lua) and a false option comment. Old editor removed (about 5900 lines). Moved-phoneme fix in with a test. Follow-ups: TASK-826 (remake the utau GIF, needs the engine), TASK-827 (utau commands act on the roll's selection; a placed note sings). Lost by design: utau.bend, utau.flatten, utau.tuning by=, :utau.note (use the pitd lane and :note.set); pitch points and vibrato drag handles were window only.
<!-- SECTION:NOTES:END -->

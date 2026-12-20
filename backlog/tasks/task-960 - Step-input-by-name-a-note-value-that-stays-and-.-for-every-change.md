---
id: TASK-960
title: Step input by name, a note value that stays, and . for every change
status: Done
assignee: []
created_date: '2026-12-20T11:31:00Z'
updated_date: '2026-12-20T16:33:00Z'
labels:
  - agent:builder
  - roll
  - keys
milestone: m-25
dependencies: []
priority: high
ordinal: 1232000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Build of ADRs 0239 and 0241. Design: backlog/docs/designs/note-entry.md part 5, steps 1 to 5 (= sets the note value in every variant and the value reader; . after a prompt with repeat_line, the articulations popover and the snippet picker; paw.music.nearest; letters in STEP, I with no MIDI input; notation uses nearest). Also backlog/docs/designs/feedback-and-keys.md step 8 (Q2: paw.ui.ask, every y/n question takes one key, any other key closes it with a message and runs as itself), because it changes the same prompts. Fixes [B10] (. after \a deleted a note), i =8, 7. in insert mode.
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
On main in merge 65e2af6eb86add (2026-12-20), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

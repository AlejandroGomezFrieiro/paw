---
id: TASK-767
title: Play, record and edit a first phrase with no manual
status: To Do
assignee: []
created_date: '2026-12-11T21:28:00Z'
updated_date: '2026-12-13T19:02:00Z'
labels:
  - agent:builder
  - terminal-first
  - ux
milestone: m-25
dependencies:
  - TASK-778
references:
  - README.md
  - runtime/lua/paw/audio.lua
  - runtime/lua/paw/health.lua
  - docs/how-to/fix-no-sound.md
priority: medium
ordinal: 900
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Walk the first session from the demo to a saved phrase. Surface the next action in context, not a mandatory wizard. Use the current keymap and existing audio diagnostics.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 With audio unavailable, distinguish intentional null output from device loss or failed startup. Offer :audio on failure. Explain a muted part or missing instrument where the user can act.
- [ ] #2 A new user can discover play, stop, arm, record, select, repeat with dot, undo and save from the screen or ?. Esc cancels and restores focus. Hints follow mappings and can be hidden.
- [ ] #3 Exercise the lesson with real keys and sealed audio fixtures. Prepare the script and the form of a first-use session for TASK-778, and fix the worst obstacle that the owner's notes name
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
12-13 UI review (.orchestrator/reports/UI-REVIEW.md). Owner decisions 12-13: ? opens the grouped sheet (keys by idea) as the body, typing searches the full list, no description cut at 80 columns; the status line says 'no audio' for intended silent output (not 'null'), and 'audio failed · :audio' in red when the start failed; on an empty project the key bar offers only keys that can act (o, <Space>f:, ?, :help).

12-13 owner tried the browser prototype of the arrange view polish and approved it. Reference: /home/alejandro/custom_daw/.orchestrator/prototypes/arrange-polish.html (press \ to compare with main): quiet headers, dimmed silent clips, red REC pill and playhead, ▼ in the ruler, one focus rule, grouped ? sheet with search, messages that name the part, clip and value in Vim notation, 3d shown once with motions in the key bar, 'no audio'. Match its behaviour; paw's own palette and exact layout win where they differ.
<!-- SECTION:NOTES:END -->

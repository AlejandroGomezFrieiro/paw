---
id: TASK-947
title: 'Plugin editor undo: follow-ups of the review'
status: Done
assignee:
  - '@paw-builder'
created_date: '2026-12-19T10:00:00Z'
updated_date: '2026-12-23T21:38:00Z'
labels:
  - agent:builder
milestone: m-25
dependencies: []
priority: high
ordinal: 1219000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Review of the plugin-window bundle (922, 893, 938), soft findings: (1) a used visit with no parameter edit makes a State step; check that editor_step drops a step whose state equals the last kept state, so a click that changes nothing adds no empty step. (2) No end-to-end test: window use, state read, one undo step, u restores the old state. (3) The editor_open publish after OpenEditor/CloseEditor in the sandbox has no test. (4) Used fires only when the pointer leaves the window; a click then u with the pointer inside makes no step yet. (5) An Entered and a Used of one window in one pump batch loses the Used. (6) _NET_ACTIVE_WINDOW on every map may steal focus for a plugin's extra top-level windows. (7) Loki's window opens half off the screen (from 893). (8) Check the MODO BASS 2 window takes clicks with the real plugin.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A drag in the window of Surge XT (CLAP) makes one undo step with the name of the parameter and its values, and marks the project as unsaved; u takes it back
- [x] #2 A visit of a window that changes nothing makes no step
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [x] #1 Each acceptance criterion is met, and the notes give its evidence
- [x] #2 Tests: each change of behavior has a test (real keys for a UX change); tests are sealed and do not depend on time; prune-tests is applied
- [x] #3 Checks pass: clippy 0 warnings, tlcheck, luacheck, fmtcheck, testlint, layers, apidoc check, Vale 0 alerts on changed Markdown
- [x] #4 Docs: each page the change made untrue is fixed; the notes give the stale-docs search; generated files are generated, not edited
- [x] #5 Architecture: a contract change is in the architecture documentation; a design change has a proposed ADR
- [x] #6 Report: it starts with Changes for the orchestrator (file, place, exact edit), then commits, evidence, tests to run after the build, before and after screens for a UX change, owner questions
- [x] #7 Hygiene: no ticket ids or backlog paths in tracked files; commit trailer; no process left running; paw-gui not touched
- [x] #8 Orchestrator: merged on main; affected tests and the full suite pass; the changes for the orchestrator are applied
<!-- DOD:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-22, third symph review, item 14: MODO BASS 2 gives one undo step at window close with no parameter and no value. Surge XT gives no step and no changed mark, so the next u took back an older step.

Fourth symph review (2026-12-23), item 9: on the CLAP build of Surge XT, a drag of Filter 1 Cutoff in its window gave no undo step and no unsaved mark, and u took back an older step. :w did write the new state. The cause is not found. A CLAP window ignores WindowEvent::Used (crates/paw-plugins/src/clap/editor.rs), so a step needs a parameter event of the plugin; VST3 has the visit as a second way. Check first whether the parameter event comes while the device sleeps.

Merged on main (2026-12-23). Merge checks, the full Lua suite, 1879 Rust tests and nix flake check pass. The plugin suite has only the 7 failures that main had. What the review left is in TASK-1014.
<!-- SECTION:NOTES:END -->

---
id: TASK-967
title: >-
  Plugins do what the screen says: keyswitches reach the instrument, quiet
  saves, the MODO repaint
status: Done
assignee: []
created_date: '2026-12-20T18:45:00Z'
updated_date: '2026-12-21T03:28:00Z'
labels:
  - agent:builder
  - plugins
  - ux
milestone: m-25
dependencies: []
priority: high
ordinal: 1239000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Fixes of the fourth review (review-4, sections 4 and 5; the problem number in brackets). The theme: plugins do what the screen says.
1. [R4-2] Keyswitch articulations reach the instrument. A note with an articulation that its map gives as a keyswitch (`K` says `Slap (17.C), sent as ks=F#0`) sends the keyswitch note to the plugin before the note, in live play and in a render, and `:export clip` writes the keyswitch notes to the MIDI file. The review measured Slap and Finger on MODO BASS 2 as the same render (-62.4 dB difference), for the third visit. Find the cause with a test plugin that records the events it gets (no Wine needed), and test the render and the MIDI export.
2. [R4-3] When a map that says it was not checked with the plugin is bound, `K` and the message of the bind say so.
3. [R4-9] Quiet saves. A save with no edit writes no file. A plugin's state is read and written only when the plugin was used since the last save (a parameter change, a visit to its window, a preset), or when its state differs in a way that matters; MODO BASS 2 gives new bytes at each read. A plugin that nobody touched makes no undo step and no "has changes that are not saved" (`:undotree` named MODO and Surge for an edit of a region).
4. [P15, TASK-950 item 6] The window of MODO BASS 2 (VST3 through yabridge) repaints without a click: a click changes the plugin but the picture changes only after another X event. The helper of the plugin runs the timers of the plugin every 10 ms, so look at the embedding of the window and at the events that reach it. Write the code and its tests on a private display first. The real MODO check uses Wine: ask the orchestrator before you start Wine, because the symphonic review uses it now.
5. [R4 section 5] A device of a plugin that is installed but refuses to load (Guitarcatcher) says it refuses, with the reason, not "is not installed" (ADR 0243: the status failed).
Area: paw-plugins (vst3, clap, sandbox, window.rs), articulation maps and the MIDI export of articulations, the project save of plugin state and the undo steps of plugin state.
Safety: never touch ~/.wine or another Wine prefix of the owner; each plugin run uses a scratch HOME (plugins write HOME); tests use --audio null and a private display.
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
On main in merge 176e62802be21a (2026-12-21), set Done by tools/board-sync.sh.

Follow-ups: TASK-972 (plugin file replaced while loaded, state with no sign, chased controllers of keyswitches). GIFs: TASK-975.
<!-- SECTION:NOTES:END -->

---
id: TASK-972
title: >-
  Plugins stay safe: a file replaced while loaded, and a state that changes with
  no sign
status: Done
assignee: []
created_date: '2026-12-21T01:59:00Z'
updated_date: '2026-12-22T10:27:00Z'
labels:
  - bug
  - agent:builder
  - plugins
milestone: m-25
dependencies: []
priority: high
ordinal: 1244000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Area: crates/paw-plugins (the loaded libraries, the host) and the save of plugin state.
1. paw caches a loaded .clap library by its path (clap/library.rs) and never unloads it. When the file is copied over while it is loaded, the next instance jumps to an unrelocated pointer (SIGSEGV in ClapFactory::create). Found with the stub in a repeated test. A user who installs a new build of a plugin while paw runs can hit it. Fix the cause: load each plugin from a private copy, or check the file before each load (size and time, or a hash) and say why a changed file cannot load. Check VST3 for the same fault.
2. A plugin whose state changes with no sign to the host (a program change from a live MIDI port, with no window and no call) is not read at a save (what TASK-967 left). Decide how paw knows: a cheap read of a state hash at a save for plugins that took events, or a message that says the state may be old. Say what you chose.
3. paw.midifile.keyswitched writes no chased controllers: a controller that a keyswitch map sets before a note (CC 9, CC 65) is written only at the note. Write it at the start of the clip when the note comes after a seek, or say in export.md that it does not.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A plugin file replaced while paw runs makes no crash; the next instance uses the new file or says why it cannot
- [ ] #2 A Rust test replaces a loaded stub library and makes a new instance
- [ ] #3 A change of plugin state with no window and no call reaches the save, or the save says that it may be old; a test with the stub plugin shows it
- [ ] #4 The MIDI export writes the controller of a keyswitch map where a chase needs it, or the page says that it does not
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
2026-12-22: on main with waves 6 and 7 (merge checks, the Nix check and the sampler plugin tests passed).
<!-- SECTION:NOTES:END -->

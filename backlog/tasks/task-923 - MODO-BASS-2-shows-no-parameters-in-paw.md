---
id: TASK-923
title: >-
  A plugin whose parameters are only MIDI controllers (MODO BASS 2) shows an
  empty panel with no reason
status: In Progress
assignee: []
created_date: '2026-12-18T20:48:00Z'
updated_date: '2026-12-18T21:02:00Z'
labels:
  - agent:builder
  - plugins
  - bug
milestone: m-25
dependencies: []
priority: high
ordinal: 1195000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found 2026-12-18 with yabridge's debug log: MODO BASS 2 gives 2081 parameters. They are JUCE's MIDI controller parameters (16 channels x 130) plus one, and the plugin maps each MIDI CC to one of them through IMidiMapping (260 getMidiControllerAssignment answers, kResultOk). paw hides parameters whose title starts with 'MIDI CC ' (crates/paw-plugins/src/vst3/factory.rs read_params), so the panel is empty. MIDI CC from a clip still reaches the plugin through midi_map. Fix: when a plugin shows no parameters, say why in the panel and in K: for this case 'MODO BASS 2 is played by MIDI: its 2080 parameters are MIDI controllers; send CC from a lane or use its window (ge)'. Check what the one other parameter is and why it is hidden.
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

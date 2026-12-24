---
id: TASK-1019
title: >-
  Surge XT does not crash when a project opens: a value that it never set is
  zero
status: Done
assignee: []
created_date: '2026-12-23T22:49:00Z'
updated_date: '2026-12-24T05:36:00Z'
labels:
  - agent:builder
milestone: m-25
dependencies: []
priority: high
type: bug
ordinal: 1291000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found at the render of the symphonic song with real plugins (2026-12-24). The helper of Surge XT (CLAP 1.3.4, patch "Taped Plucks") dies with SIGSEGV soon after the open: "Surge XT on Synth Arp stopped working: it crashed (a memory fault)". The part is then silent in playback until :device.restart. The symphonic evaluation saw a crash, a hang or a broken connection of Surge at an open or in a render in each of its reviews.
Evidence: three core dumps with the same trace, two of the evaluation and one of this render: SurgeStorage::note_to_pitch_ignoring_tuning, from Delay::setvars, Delay::processBlock, Effect::process_ringout, SurgeSynthesizer::process, clap_direct_process, on the thread plugin-audio. The traces are in target/evidence/surge-crash*.txt of the main checkout, and one core is there too.
Probable cause, not proven: the pitch table is read with a value that is not valid, because the main thread loads the state (clap/controller.rs load_state) while the audio thread processes blocks. Surge loads a patch on the main thread when it thinks that its audio does not run yet. In that case the first block and the load can run at the same time. CLAP allows state.load while the plugin processes, so this would be a fault of Surge that a host can avoid. ClapController::stopped already holds the audio off for a deactivation.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The cause is shown with a test program or a loop that makes the crash with the old code, and the count of runs before and after
- [x] #2 A project with Surge XT parts opens and renders many times in a row under load with no crash
- [x] #3 A change of the state during playback (undo, a preset, a state lane) works as before, and the sound does not drop longer than before
- [x] #4 The rule applies to each CLAP plugin, and the report says if VST3 and LV2 need it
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
Started 2026-12-24: a builder reproduces the crash first.

The probable cause in the description is wrong: there is no race. Surge XT 1.3.4 never sets LFOModulationSource::output_multi and reads it in the first block after a state goes in. With what the heap held there, a delay time is not a number and the delay reads outside its table. One thread is enough: 200 of 200 runs crash with filled memory, and 0 of 200 with one block before the state. The core has these values. First fix sent back (2026-12-24): it exports only operator new, so a plugin with its own new and delete gets a wrong pair (seen in a test of the orchestrator).

Merged on main (2026-12-24) after three rounds: paw exports malloc, aligned_alloc and posix_memalign that give zeros. Merge checks, the plugin suite and nix flake check pass, and the release build exports the three. ADR 0279.
<!-- SECTION:NOTES:END -->

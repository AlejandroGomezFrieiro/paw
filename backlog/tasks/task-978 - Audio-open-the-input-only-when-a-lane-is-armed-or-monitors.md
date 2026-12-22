---
id: TASK-978
title: 'Audio: open the input only when a lane is armed or monitors'
status: In Progress
assignee: []
created_date: '2026-12-21T17:35:00Z'
updated_date: '2026-12-22T07:25:00Z'
labels:
  - agent:builder
milestone: m-25
dependencies: []
priority: high
ordinal: 1250000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Owner decision 2026-12-21 (was an open question of TASK-966): a plain paw session must not open the default audio input at start; the input opens when a part is armed for recording or monitors, and stays open once opened. Design (investigated 2026-12-21): (1) The engine already tracks listening (engine/mod.rs: some part hears an audio input, set in apply.rs set_input when channels>0 and monitor||armed). (2) The session owns the stream (session/engine.rs pub stream: Stream) and knows the model's armed/monitor state on the main thread. (3) cpal.rs cpal::start builds the input stream at start when opts.input; restructure so the input device is chosen at open (choose_input) but the stream is built on demand: keep an InputStarter (device, config, ring writer, shared, lost) in Running, add Running::open_input() -> Result<u32> (channels), and Stream::open_input in backend.rs delegating to it (null/stepped backends: no-op, their input_channels already comes from test_input). (4) BackendOptions gains a defer flag (or the session passes input=false with the intent kept) so cpal::open chooses the device but defers the stream when nothing is armed yet; the session calls stream.open_input() after flush/sync when any part is armed or monitoring, and updates stream.info.input_channels (start_take reads it, session/engine.rs:603). (5) engine_restart (devices view) applies the same rule. WARNING: the cpal path cannot be run in the dev environment (no audio device; tests use --audio null, and the null backend ignores opts.input entirely - its input_channels comes from test_input). Real-hardware verification by the owner is required before this merges. Keep-open-once-opened (no close on disarm) is the proposed simplification; the owner can ask for close-on-disarm.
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
2026-12-22, decided: the input closes when the last lane is disarmed. The merge still waits for the owner's check on the real microphone.
<!-- SECTION:NOTES:END -->

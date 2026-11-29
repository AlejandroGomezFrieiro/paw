---
id: TASK-408
title: >-
  Clip waveforms line up with the sound to the pixel: a clip's start and the
  recorded audio coincide
status: Done
assignee: []
created_date: '2026-11-29T07:34:00Z'
updated_date: '2026-11-29T09:35:00Z'
labels:
  - agent:builder
  - bug
  - ux
milestone: m-15
dependencies: []
priority: high
ordinal: 477000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Owner 2026-11-29: 'misalignment issues, in particular with the kitty clips where the start of the clip does not seem to coincide with the actual sound recording. That needs to improve to professional level.'

Diagnose first, with evidence, then fix. Candidates (orchestrator, not checked): (1) the waveform drawing of an audio clip ignores the clip's offset into its file (recording sets offset = latency + pass.seconds in session/recording.rs add_recorded_audio), so the picture starts at the file's start while the sound starts later; (2) a clip that starts inside a terminal cell is drawn from the cell's left edge (cell rounding) instead of its pixel, in the kitty graphics path (crates/paw-tui/src/graphics.rs, the arrange strips in runtime/lua/paw/views/arrange_part.tl); (3) the recording latency compensation itself (record_latency) is wrong, so the sound is really late; (4) peaks are computed at a different rate/stretch than playback. Earlier work: TASK-271, TASK-325 (one time axis).

Professional level means: the first sample of a transient is drawn at the pixel of its time, at every zoom, in kitty graphics and in half-block cells (to the half cell), and a recorded click played back with the metronome lines up within one buffer.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A report of the cause with evidence (a test that fails before the fix)
- [ ] #2 A clip with an offset, a clip that starts inside a cell, and a stretched clip each draw their first transient at the pixel of its time (golden screens or pixel tests of the strip), kitty and cell paths
- [ ] #3 A loopback test with the null backend: a recorded impulse lands on the beat it was played to (within one sample after latency compensation)
- [ ] #4 Screens before and after in the report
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
On main in merge fd7ac652 (2026-11-29), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

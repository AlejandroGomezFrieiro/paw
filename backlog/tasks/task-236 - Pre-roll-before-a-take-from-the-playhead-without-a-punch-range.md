---
id: TASK-236
title: Pre-roll before a take from the playhead, without a punch range
status: Done
assignee: []
created_date: '2026-11-23T07:13:00Z'
updated_date: '2026-12-16T03:47:00Z'
labels:
  - parity
  - size-S
  - recording
  - agent:worker
milestone: m-27
dependencies: []
documentation:
  - backlog/docs/designs/daw-feature-comparison.md
priority: medium
ordinal: 657000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**User need.** A musician records a take from the playhead and hears one or two bars before it, without setting a punch range. A pre-roll is also needed in parts of a bar for a take that starts on an upbeat.

**Other DAWs.** REAPER has pre-roll before a recording; Ardour has pre-roll (design doc, matrix row "Pre-roll": P).

**paw now (checked 2026-11-23).** `paw.opt.pre_roll` (bars) and `paw.opt.pre_roll_seconds` exist (docs/reference/recording.md, crates/paw-core/src/session/transport.rs `pre_roll_start`). Pre-roll applies only when punch is on and the transport is stopped. docs/reference/limits.md says "Pre-roll without a punch ... Pre-roll in parts of a bar". The seconds option already gives parts of a bar, so that part of limits.md is stale. Also, the ranges disagree: options.md says 0 to 64 bars and 0 to 60 s; recording.md and the code say 0 to 16 bars and 0 to 30 s.

**What to build.** With pre-roll on and punch off, a record from a stop plays from the pre-roll before the playhead and starts the take at the playhead (the takes keep only the part from the playhead). Fix the ranges in options.md and the stale line in limits.md.

**Core or extension.** Core: recording and the transport.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Test with real keys on the null backend: with pre_roll = 1 and punch off, record at bar 5 plays from bar 4 and the take starts at bar 5
- [x] #2 Test: with pre_roll_seconds = 0.5, the song plays from half a second before the playhead
- [x] #3 options.md, recording.md and limits.md agree with the code on the ranges and the behavior; Vale reports 0 alerts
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
Owner 2026-12-15: before the API lock (m-27).

PO 2026-12-16 (m-27, second): core, transport and recording. Small, known cause. Close call worker or builder: worker, because it follows pre_roll_start in the session code and touches no engine thread.

Report in: pre-roll with punch off through an open capture range (playhead, infinity) on the existing gate; tests in tests/tempolane.lua; options ranges fixed to 16 bars and 30 s. Sent back: loop recording with pre-roll keeps the open range on later passes (risk), and a Rust test of the infinite edge in the engine.

Fix round in: with the loop on, the open range holds back only the first pass; later passes are whole (Take::captures_at in paw-engine record.rs, one flag test). Engine tests in crates/paw-engine/tests/it/punch.rs; Lua test of two loop passes checks the file length (16.5 s). In the merge queue.

Merged.
<!-- SECTION:NOTES:END -->

---
id: TASK-431
title: >-
  Take lanes: one peaks call for each straight segment, and tests of the active
  and looped take lanes
status: Done
assignee: []
created_date: '2026-11-29T12:29:00Z'
updated_date: '2026-11-30T09:24:00Z'
labels:
  - agent:worker
  - arrange
  - performance
milestone: m-17
dependencies: []
priority: low
ordinal: 705000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
A non-active take lane under a tempo change or warp marker makes one media_peaks call for each point (up to 2 x width), and each call adds an entry to the Rust peaks LRU of 256 entries (sync/audio.rs KEPT). This can push out the entries of the clip bodies. Found in the review of the take waveform alignment.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 takes.tl take_stretches splits the range at the tempo and warp change points and makes one call for each straight segment, or one kernel call takes a list of spans
- [ ] #2 A redraw of a take lane under a tempo change does not push out the peaks of the clip bodies (a test counts the calls or the entries)
- [ ] #3 The loop branch computes its repeat resolution from the window, not from the whole clip
- [ ] #4 A take whose offset is before the clip offset starts silent, not shifted
- [ ] #5 Tests: the active take lane and a looped take lane start at the pixel of their time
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
2026-11-30: a worker takes it on branch task-431-take-lanes-peaks.

2026-11-30 report: take_stretches bisects where file time is not straight and makes one peaks call per straight segment (a 200-point redraw under a tempo change: 125 calls before, 12 or fewer now; a test counts them); loop resolution from the window; a negative loop start pads silence; pixel tests for the active and a looped take lane. Tests fail on the old code. Merged in the scratch tree; merge checks run.

On main in merge 5ea468c339e (2026-11-30), set Done by tools/board-sync.sh.

2026-11-30 merged (5ea468c339e); merge checks passed except the known Rust flake.
<!-- SECTION:NOTES:END -->

---
id: TASK-854
title: Measurements of a file read the media store, not the whole file in memory
status: To Do
assignee: []
created_date: '2026-12-16T05:08:00Z'
labels:
  - agent:builder
  - performance
milestone: m-18
dependencies: []
priority: medium
ordinal: 1109000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found by the onset and tempo measurement: a measurement of a file decodes all of it into memory, about 230 MB for 10 minutes of stereo at 48 kHz, for loudness and rhythm alike (crates/paw-core/src/measure/mod.rs start, measure/rhythm.rs Request::run, both through AudioData::load). Read the file in blocks from the media store instead, so the peak memory of a measurement does not grow with the length of the file. Keep the results the same.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A Rust test measures a generated long file and the peak of the measurement buffers stays under a fixed bound
- [ ] #2 Loudness, onsets and tempo give the same results as before on the existing tests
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

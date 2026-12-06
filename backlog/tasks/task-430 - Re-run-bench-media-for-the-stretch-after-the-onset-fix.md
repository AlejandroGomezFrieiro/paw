---
id: TASK-430
title: Re-run bench/media for the stretch after the onset fix
status: To Do
assignee: []
created_date: '2026-11-29T11:46:00Z'
updated_date: '2026-12-06T19:54:00Z'
labels:
  - agent:worker
  - performance
milestone: m-18
dependencies: []
priority: low
ordinal: 704000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The tonal stretch now holds onsets and Auto also measures spectral flatness (one more FFT pass). The row 'auto (chose tonal)' of bench/media may now choose differently. Re-run bench/media with a release build (CI or the owner's machine) and update its rows.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 bench/media rows for tonal, percussive and auto are measured again and dated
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
PO 2026-11-29: run this after TASK-448 (adaptive resolution), so one run measures both.

2026-11-30: a worker re-runs the rows on branch task-430-stretch-bench.

2026-11-30: blocked for agents: the guard hook refuses release builds outside CI, and the rows need a release build. Owner: run bench/media on your machine or in CI (bench/media/run.sh <release bin> <dir>, the stretch rows several times, median and spread, and the auto picks line), or allow the bench/media manifest in the hook.

2026-11-30: after TASK-448, files with tones closer than 32 Hz take the 16384 frame (about 1.5x the time); the rows measured again should say which layout each file took.

Milestone moved from m-15 to m-18: a bench rerun on a release build. It does not gate the release.
<!-- SECTION:NOTES:END -->

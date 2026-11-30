---
id: TASK-448
title: 'Tonal stretch: adaptive frequency resolution'
status: Done
assignee: []
created_date: '2026-11-29T17:45:00Z'
updated_date: '2026-11-30T08:36:00Z'
labels:
  - agent:builder
  - audio
milestone: m-15
dependencies:
  - TASK-429
priority: medium
ordinal: 712000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The tonal stretch uses one FFT size. Tones less than 3 bins apart blur, and the close-tones fix leaves the rest. Choose the resolution from the material. Then TASK-430 runs bench/media again.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The stretch picks its FFT size from the material, and a test with close tones passes
- [ ] #2 The sound of material with no close tones does not change (null test)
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
2026-11-30: a builder takes it on branch task-448-adaptive-resolution.

2026-11-30 report: an analysis pass picks the long frame (8192 or 16384) and the crossover (400-600 Hz up to 1.6-2.4 kHz) from the held tones; vibrato does not count. Close tones 200+220 Hz and 1000+1070 Hz measure under -40 dB between them at 0.5x and 2x (fails on main); sound with no close tones is bit-identical (24 renders). The long frame costs about 1.5x. Bake version paw.stretch/4. A review runs.

2026-11-30 review: merge-ready, no hard findings. Orchestrator decision on the soft point: a harmonic series of one note does not count as close tones, so sustained bass keeps today's sound (nobody has listened to the new path on bass, and no test covers a bend). One small round: that rule with bass tests, a cancel check in the analysis, a doc wrap, the stretching page.

2026-11-30 round 2 in: the harmonics of one note are not close tones (bass at 55 Hz, 100 Hz with vibrato, and a slide keep the default layout; harm80 bit-identical again; only c3chord, with a real 31 Hz pair, changes); the analysis stops on cancel. Merged in the scratch tree with MX-3; full merge checks run.

On main in merge 0ea2510882f (2026-11-30), set Done by tools/board-sync.sh.

2026-11-30 merged (0ea2510882f) with MX-3; full merge checks and nix flake check passed.
<!-- SECTION:NOTES:END -->

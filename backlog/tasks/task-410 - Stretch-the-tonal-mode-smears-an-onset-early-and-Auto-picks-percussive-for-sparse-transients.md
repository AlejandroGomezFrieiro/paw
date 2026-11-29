---
id: TASK-410
title: >-
  Stretch: the tonal mode smears an onset early, and Auto picks percussive for
  sparse transients
status: Done
assignee: []
created_date: '2026-11-29T08:32:00Z'
updated_date: '2026-11-29T12:05:00Z'
labels:
  - agent:builder
  - bug
  - audio
milestone: m-15
dependencies: []
priority: high
ordinal: 479000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found by TASK-408 (2026-11-29): the phase vocoder (tonal stretch) puts a click 300 to 680 samples before its time; WSOLA (percussive) is exact. Auto picks tonal for a sparse click, so a stretched drum or a tempo change smears its attacks early: a pro-level fault. Fix the tonal mode's onset handling (transient detection with phase reset / locking at onsets, as the established phase-vocoder designs do), and make Auto pick percussive or a hybrid for sparse transients.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A click stretched 1.5x in tonal mode starts within 1 ms of its time (Rust test against a computed position)
- [ ] #2 Auto picks a mode that keeps onsets for a drum loop and a sparse click, and tonal for a sustained chord (tests on generated signals)
- [ ] #3 The waveform tests of TASK-408 pass with tonal stretch too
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
On main in merge ac452eea (2026-11-29), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

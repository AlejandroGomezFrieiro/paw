---
id: TASK-429
title: 'Tonal stretch: tones less than 3 bins apart blur into one peak'
status: Done
assignee: []
created_date: '2026-11-29T11:46:00Z'
updated_date: '2026-11-29T18:05:00Z'
labels:
  - agent:builder
  - audio
milestone: m-15
dependencies: []
priority: medium
ordinal: 595000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found by the onset fix of the tonal stretch (2026-11-29): a minor triad at 220/261/330 Hz comes out about -11 dB off its tones at 0.5x, on main too. The peak picker of the phase vocoder needs 5 bins around each peak, and at 2048 points and 48 kHz a bin is about 23 Hz. Fix with a larger frame for the low band (multi-resolution) or a peak picker of 3 bins; measure the power off the tones before and after.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A minor triad at 220/261/330 Hz stretched at 0.5x and 2x keeps each tone: power off the tones under -40 dB
- [ ] #2 The onset tests and the chord test of stretch.rs still pass
- [ ] #3 The bake TOOL version is raised if the output changes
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
PO 2026-11-29: built, waiting for the merge (in the merge chain now).

Merged on main 2026-11-29 (0a05258d) after the full suite; one guide test fixed at the merge (paw.messages is a module).
<!-- SECTION:NOTES:END -->

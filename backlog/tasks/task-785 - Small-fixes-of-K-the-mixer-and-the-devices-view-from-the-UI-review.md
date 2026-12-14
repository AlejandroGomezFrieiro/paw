---
id: TASK-785
title: Small fixes of K, the mixer and the devices view from the UI review
status: Done
assignee: []
created_date: '2026-12-13T15:40:00Z'
updated_date: '2026-12-14T17:39:00Z'
labels:
  - agent:worker
  - ux
milestone: m-25
dependencies: []
priority: medium
ordinal: 1040000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the UI review of 12-13 (.orchestrator/reports/UI-REVIEW.md, the K, mixer and devices rows): K lists devices under 'lanes' with no devices label; K on an audio take shows 'no seed:' and the full file path; the mixer meter and fader share one scale (a -19.5 dB peak fills to the -6 tick); -inf when idle; A L on all 36 parameter rows of the devices view; the amber focus colour on the inner inspector bar, not the panel title; a stray C in the piano roll at row 3.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 One golden frame per view shows each fix
- [ ] #2 The mixer meter follows a meter law of its own, separate from the fader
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
12-14 merged: K devices label, file name, recorded take; meter law apart from the fader on the same dB marks; blank peak below -60 dB; A and L only on the cursor row, L also on each bound row (cached set); key C label at 120 cols. Focus colour moved to TASK-766. Orchestrator fixed a leak of :roll.rulerrows in the new test.
<!-- SECTION:NOTES:END -->

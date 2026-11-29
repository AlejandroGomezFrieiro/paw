---
id: TASK-411
title: Take lanes draw their waveforms through the time axis (clip_peaks with ranges)
status: Done
assignee: []
created_date: '2026-11-29T08:32:00Z'
updated_date: '2026-11-29T12:37:00Z'
labels:
  - agent:worker
milestone: m-17
dependencies:
  - TASK-309
priority: medium
ordinal: 480000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found by TASK-408: take_body in runtime/lua/paw/views/arrange_part.tl still uses the approximate 'aligned' binning that TASK-408 removed from clip bodies. Use paw.api.clip_peaks(id, n, from, to) as the clip body does, so take lanes line up to the pixel too. Starts after TASK-309 (lanes and takes) merges.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A take lane's waveform starts at the pixel of its sound (the cases of tests/waveform_time.lua on a take lane)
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
Merged on main 2026-11-29 (acbbe80f). Review: MERGE. Follow-up TASK-431.
<!-- SECTION:NOTES:END -->

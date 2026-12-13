---
id: TASK-790
title: >-
  tests/export.lua: the cancel test renders a 1500 s source and holds about 900
  MB
status: Done
assignee: []
created_date: '2026-12-13T18:07:00Z'
updated_date: '2026-12-13T22:21:00Z'
labels:
  - agent:worker
  - tests
milestone: m-24
dependencies: []
priority: high
ordinal: 1045000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From TASK-628 (12-13): tests/export.lua:125 'cancelling during the encode stops it and leaves nothing' builds a 1500 s stereo 48 kHz ffmpeg sine (line ~132). The part peaks at 888-960 MB resident, the only part over 400 MB, and keeps PAW_SUITE_HEAVY high. Shorten the source while the cancel check still cancels during the encode (use a stepped or blocked encoder, not a long file). Check whether the render thread's freed pages stay in its own mimalloc heap (mi_collect collects only the calling thread).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The part peaks under 400 MB and the test still fails when the cancel does nothing (mutation)
- [ ] #2 If the render thread keeps freed pages, say so with numbers and propose the fix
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
12-14: merged (orchestrator review; merge check all passed). Part peak 895 -> 73 MB; mutation fails. AC2 follow-up TASK-796.
<!-- SECTION:NOTES:END -->

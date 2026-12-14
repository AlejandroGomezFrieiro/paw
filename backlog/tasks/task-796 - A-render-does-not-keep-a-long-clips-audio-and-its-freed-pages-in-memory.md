---
id: TASK-796
title: A render does not keep a long clip's audio and its freed pages in memory
status: Done
assignee: []
created_date: '2026-12-13T21:42:00Z'
updated_date: '2026-12-14T20:30:00Z'
labels:
  - agent:builder
  - perf
  - engine
  - memory
milestone: m-25
dependencies: []
priority: medium
ordinal: 1051000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found 12-13 by the export test's measurement: a render of a 1500 s stereo clip held ~576 MB (the engine loads clip audio whole) and resident stayed at 642 MB after the render while the Lua heap was 16 MB (freed pages kept; mi_collect only frees the calling thread's pages, the render thread's heap is not collected). Profile first (resident before, during and after a render of a long clip), then: collect the render thread's heap when it ends (mi_collect(true) on that thread), and stream or map clip audio for a render instead of loading it whole if the profile shows it is the cost. Goal: resident after a render returns to within 50 MB of before; a render of a 25-minute clip peaks under 200 MB above the idle paw.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Resident memory after a render of a long clip returns to within 50 MB of before (measured, numbers in the notes)
- [x] #2 A render of a 25-minute stereo clip peaks under 200 MB above the idle paw, or the notes show why it cannot and a ticket for the rest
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
12-14 merged after a review round. Memory of a 25-min stereo clip (main to branch, MB): decode peak 929 to 188, render peak 624 to 72, after the render 624 to 69 (idle 63-69). A render gives back only the pages of its span's files (test: a file outside the span keeps its pages). Follow-ups TASK-815 (playback), TASK-816 (stretched sounds). The cost was file pages of the decoded map, not the heap (mi_collect gave 1 MB).
<!-- SECTION:NOTES:END -->

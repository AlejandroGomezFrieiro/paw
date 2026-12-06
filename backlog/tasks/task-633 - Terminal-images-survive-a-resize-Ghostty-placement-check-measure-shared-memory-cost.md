---
id: TASK-633
title: >-
  Terminal images survive a resize; Ghostty placement check; measure shared
  memory cost
status: To Do
assignee: []
created_date: '2026-12-05T22:29:00Z'
updated_date: '2026-12-06T09:15:00Z'
labels:
  - agent:worker
milestone: m-18
dependencies: []
references:
  - https://github.com/zenbu-labs/terminal-browser/tree/main/pixel
priority: low
ordinal: 901000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Three small points about the life of kitty images in the terminal frontend (crates/paw-raster/src/kitty.rs, crates/paw-tui/src/graphics.rs).

1. Resize. `Images::clear` sends `DELETE_ALL` and forgets every hash on each change of size, so each piece of each picture goes to the terminal again. The pieces are kept by a hash of their pixels, so they stay correct while the size of a cell in pixels does not change. On a resize that keeps the cell size, delete only the placements and keep the images. First check, in kitty, Ghostty, herdr and WezTerm, that no terminal drops images on a resize; where one does, place again (`again`), as for WezTerm.
2. Replace in Ghostty. PixelGUI deletes a placement before it places a new one with the same id, only in Ghostty. Check whether paw leaves a stale picture in Ghostty or herdr when a placement moves; fix it only if it does.
3. Shared memory. Each new piece calls `shm_open`, `set_len` and a write. Measure this cost for an edit that sends many pieces (counters, not wall time on the shared machine). Only when it is a large part of the frame, keep a pool of objects made before (PixelGUI keeps 10 for each power-of-two size, filled by a thread).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A resize that keeps the cell size sends no image again, and a test checks the bytes
- [ ] #2 The notes give the result of the Ghostty and herdr check, and the fix if one was needed
- [ ] #3 The notes give the measured cost of shared memory per piece, and the pool only if the cost is large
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
12-06 triage: moved to m-18 (polish, not a release blocker).
<!-- SECTION:NOTES:END -->

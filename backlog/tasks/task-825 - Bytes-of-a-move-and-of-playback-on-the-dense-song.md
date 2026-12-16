---
id: TASK-825
title: Bytes of a move and of playback on the dense song
status: Done
assignee: []
created_date: '2026-12-14T22:13:00Z'
updated_date: '2026-12-16T01:38:00Z'
labels:
  - agent:worker
  - performance
  - ui
milestone: m-25
dependencies: []
priority: medium
ordinal: 1080000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The visual hierarchy ticket measured changed cells (move j 544 to 552, playback 24, recording 25, all partial frames). Measure the bytes with bench/profile/response.py on a release build, and look at why a j move changes about 544 cells (two rows of head and body background) when the cursor row band could be fewer.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A row in bench/RESULTS.md with bytes and frame_bytes of a move and of playback, before and after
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
12-15 PO: overlaps TASK-764 (redraw only changed rows). Keep this ticket as the measure: take the before row now, and the after row when 764 lands. Do not change the painter here; send a fix of the 544 cells to 764 as a finding.

Before row (release, large song, 187x56, 3 runs, min to max of medians): j/k stopped 496 bytes, frame 480; j/k playing 687-689, frame 531; playback frame 200-202; idle 0. Playback 20 s: 228260-230465 bytes in 1132-1153 frames. CPU noisy at load 27-49, not a result. Keep open: the after row comes when 764 lands, same commands (response.py keys --only motion; response.py cost --only idle,play --secs 20).

Before row merged on main. The after row waits for 764; a new worktree then.

After row (release at e61727b, same commands, 3 runs): j/k stopped 485 bytes (-2.2 %), frame 469 (-2.3 %); j/k playing 676-687 (about -1 %), frame 531 (0); playback 197 bytes per frame, 20 s 229021-229080 bytes in 1161-1162 frames; idle 0. Bytes stay about the same, as the writer already compared frames. In the merge queue.

Merged.
<!-- SECTION:NOTES:END -->

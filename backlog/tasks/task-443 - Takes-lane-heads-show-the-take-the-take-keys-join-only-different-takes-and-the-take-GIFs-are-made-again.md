---
id: TASK-443
title: >-
  Takes: lane heads show the take, the take keys join only different takes, and
  the take GIFs are made again
status: Done
assignee: []
created_date: '2026-11-29T17:45:00Z'
updated_date: '2026-11-30T10:51:00Z'
labels:
  - agent:worker
  - takes
  - ux
milestone: m-17
dependencies:
  - TASK-314
priority: low
ordinal: 707000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Follow-ups of the takes keys and screens. The lane head shows the take and the piece count. The head code leaves arrange.tl. Two keys and one function have faults.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The lane head draws the take row and the head take; draw_take_row moves out of arrange.tl into its own module, with a test
- [ ] #2 The keys ] and [ do not join two pieces that play the same take, with a test with real keys
- [ ] #3 join_pieces keeps the right name when the pieces have a user name and a take name; the bug has a test that fails before the fix
- [ ] #4 The scene scripts tui-takes.sh and tui-tour.sh are run again and their GIFs are made again (tui-tour.sh is stale since the visual mode change)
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
2026-11-30: a worker takes it on branch task-443-take-heads-and-gifs.

2026-11-30 report: the take row moves to arrange_takes.tl; the head shows the take and the piece count; ] and [ in the arrange view never join pieces of one take (a real-key test documents it; the roll's ]t joins pieces that end up on one take, which keeps the sound with fewer pieces: kept, orchestrator decision); joined_name keeps the user's name over a take name (test fails before the fix); tui-takes and tui-tour GIFs remade. Merges after TASK-451.

2026-11-30: merging with TASK-468; merge checks run.

On main in merge be7cae1058e (2026-11-30), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

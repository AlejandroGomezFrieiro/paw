---
id: TASK-462
title: >-
  Piano roll: keep the moves of a clip and their owners in a cache that changes
  in place
status: Done
assignee: []
created_date: '2026-11-29T23:49:00Z'
updated_date: '2026-11-30T09:45:00Z'
labels:
  - perf
  - agent:builder
  - follow-up
milestone: m-15
dependencies: []
ordinal: 726000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Follow-up of TASK-423 and TASK-424. After each edit of notes or moves, the next frame of the roll reads all the moves of the clip and their owners again. On 10 000 notes with a bend on each (dev build, under load), + then - on a note takes 121 ms (budget 60), and l in the velocity lane 24 ms (15). Keep the moves and owners in a cache that the kernel changes in place with each edit. Bench rows in bench/RESULTS.md.
<!-- SECTION:DESCRIPTION:END -->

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
2026-11-30: a builder takes it on branch task-462-roll-moves-cache.

2026-11-30 report: the kernel keeps the moves and owners Lua last read (up to 16 clips, a token); paw.api.clip_control_changes gives only what changed; paw.clip_moves patches in place. Dev bench: bend-on-each-note +/- 79 to 25 ms (budget 60), velocity lane l 19 to 6.5 ms (budget 15). ADR 0080 proposed (new API). An opus review runs.

2026-11-30 review: merge, no hard findings (two readers or an evicted copy give a full read, never a wrong diff). Soft points in TASK-467. Merged in the scratch tree; merge checks run.

On main in merge 5c0b11655fb (2026-11-30), set Done by tools/board-sync.sh.

2026-11-30 merged (5c0b11655fb); merge checks passed except the known Rust flake. ADR 0080 accepted; 08-concepts and ADR 0072 updated. Follow-up TASK-467.
<!-- SECTION:NOTES:END -->

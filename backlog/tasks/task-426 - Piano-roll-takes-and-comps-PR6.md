---
id: TASK-426
title: Piano roll takes and comps (PR6)
status: Done
assignee: []
created_date: '2026-11-29T11:39:00Z'
updated_date: '2026-11-30T01:26:00Z'
labels:
  - agent:builder
  - ux
  - bundle
milestone: m-17
dependencies:
  - TASK-423
  - TASK-314
priority: high
ordinal: 519000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Bundle PR6 of the piano roll design (backlog/docs/designs/piano-roll.md, part 18 "Takes and comps in the roll"; the owner approved the design and its recommendations on 2026-11-29). Bundle PR6. Milestone m-17. Label `agent:builder`. Size M. Waits for TK (TASK-314). Read the design first: its golden screens are the targets, blessed in tests/roll_ux.lua with a real-key test beside each.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 `]t` `[t` are takes in the roll. `Tab` `S-Tab` keep the parts. `paw.opt.keys = "classic"` keeps the old `]t`.
- [ ] #2 `\t` and the `┄` layer. The comp row. The takes lane in `\l`.
- [ ] #3 `\c` in visual and normal mode, one undo step, and the rule of a note that crosses an edge (a test).
- [ ] #4 Take and comp edges are objects of `w` `b` `e`.
- [ ] #5 A derived take is read-only, with `\s` and `:lane.render`.
- [ ] #6 Golden screens `takes-80`, `takes-120`, `derived-80`.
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
2026-11-30: ready (takes TASK-314 and the lane host TASK-423 are on main). Starts after TASK-424 merges: both change the piano-roll files.

2026-11-30: a builder builds it on branch task-426-roll-takes, after PR4 merged.

2026-11-30 report: all six criteria met with tests (11 in the takes tests, the three golden screens). Bench far over budget on 10 000 notes with 4 takes (dev build): ]t [t 834 ms (60), \c u 457 ms (120); cause given: take data in clip.meta makes each clip read convert all takes. ADR 0074 proposed. An opus review runs; a key over the 100 ms rule should not merge.

2026-11-30 review: send back for one hard defect: the derived-take lock does not cover the operators (dd, x, p, visual > +, lane +) when the roll shows one clip. Speed: a memo of the clip read per edit count now; under 100 ms needs the take content out of meta, which is TASK-463 (high, a contract change); the arrange ]t on main has the same cost. PR6 merges after the fix and the memo.

2026-11-30 fix round in: view:clip() gives the locked handle for a derived take (a real-key test refuses dd, visual > and a lane +); one memo of each MIDI clip read per edit count, shared by Clip:get, takes.clip_of and the take message; stale in the header. Bench (dev build, load 2-3.5): roll ]t [t 593 ms (was 834), arrange ]t [t on main's path 456 ms, \c u 443 ms. Full suite passes. A short opus review checks the shared memo.

2026-11-30 review of the fix round: merge, no hard findings (the lock reaches every edit path; no caller mutates the shared clip table). Before the merge: the memo skips clips with a source file (their missing tag), roll_clips uses the one memo, a direct test of the memo across undo and load.

2026-11-30: the three small points are in (clips with a source file are read fresh; one memo; a memo test across rename, undo, redo and load). Merged in the scratch tree; merge checks run.

On main in merge ae8dc57b26 (2026-11-30), set Done by tools/board-sync.sh.

2026-11-30 merged (ae8dc57b26), all merge checks passed. ADR 0074 accepted. The take step stays over 100 ms until TASK-463.
<!-- SECTION:NOTES:END -->

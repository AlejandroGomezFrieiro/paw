---
id: TASK-1011
title: A render says which parts it holds, and its advice fits the file
status: Done
assignee: []
created_date: '2026-12-23T18:23:00Z'
updated_date: '2026-12-24T08:47:00Z'
labels:
  - agent:worker
  - ux
milestone: m-25
dependencies: []
priority: medium
type: bug
ordinal: 1283000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Fourth symph review, section 4, items 10, 11, 13 and 15.
(1) :t/Vln I/export x.wav tap=pre renders three parts whose names hold the words, and "wrote x.wav" does not say so. (2) A pattern of :t/.../ and of / has no anchor for the start and the end of a name (runtime/lua/paw/ex.tl), so Bass finds six parts. (3) clip_words in runtime/lua/paw/render.tl says "lower the master" for tap=pre, where the master is not in the file. (4) In a queue, "plays 1 clip and has no sound in the file" does not name its file. (5) :volume on a part whose volume lane plays sets the fader (change_parts in defaults/common.tl), the lane decides the level, and no word says so. (6) The DAWproject export says "automation of parameters paw did not write" for the level of a group.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The message of a render of some parts gives their count, and their names when they are few
- [x] #2 ^ and $ work in / and in :t/.../
- [x] #3 The advice for a file over full scale with tap=pre does not name the master
- [x] #4 Each error and warning line of a queue names its file
- [x] #5 :volume on a part with a volume lane in read mode says that the lane sets the level
- [x] #6 The line of the DAWproject export is true, or the automation is written
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [x] #1 Each acceptance criterion is met, and the notes give its evidence
- [x] #2 Tests: each change of behavior has a test (real keys for a UX change); tests are sealed and do not depend on time; prune-tests is applied
- [x] #3 Checks pass: clippy 0 warnings, tlcheck, luacheck, fmtcheck, testlint, layers, apidoc check, Vale 0 alerts on changed Markdown
- [x] #4 Docs: each page the change made untrue is fixed; the notes give the stale-docs search; generated files are generated, not edited
- [x] #5 Architecture: a contract change is in the architecture documentation; a design change has a proposed ADR
- [x] #6 Report: it starts with Changes for the orchestrator (file, place, exact edit), then commits, evidence, tests to run after the build, before and after screens for a UX change, owner questions
- [x] #7 Hygiene: no ticket ids or backlog paths in tracked files; commit trailer; no process left running; paw-gui not touched
- [x] #8 Orchestrator: merged on main; affected tests and the full suite pass; the changes for the orchestrator are applied
<!-- DOD:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
For the cause of a silence there is one text, silence.cause, made only in runtime/lua/paw/silences.tl (TASK-1009, on main).

Merged on main (2026-12-24). Merge checks, the plugin suite and nix flake check pass. Criterion 6: paw already wrote the volume lane of a group; the line came from a lane of a send level, which paw now writes. Left: TASK-1024, TASK-1025, TASK-1027.
<!-- SECTION:NOTES:END -->

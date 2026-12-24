---
id: TASK-1023
title: After the user takes a loop of routes out, the open leaves out no route
status: Done
assignee: []
created_date: '2026-12-24T06:19:00Z'
updated_date: '2026-12-24T22:48:00Z'
labels:
  - agent:builder
milestone: m-25
dependencies: []
priority: medium
ordinal: 1295000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found by the property test of session/folder/kept/props.rs in work on parts from outside (2026-12-24). The builder says that the code of main before that work has it too, with no part from outside: after one route of a loop of three goes, an open can still leave out a group. It comes at 6000 cases with PROPTEST_RNG_SEED=7, and not in the 256 cases of the normal run. The nightly run of 10000 cases can fail with it. Input: first = [(Send,2,5),(Output,0,3),(Group,6,2),(Group,5,0)], out = 2, edits = [Add(0), Link(Group,1,5)], no outside part. A group that is left out changes what the musician hears and sees, and the message tells of a loop that is not there.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 An example test has the input, and fails on the old code
- [x] #2 The property test passes 10000 cases with seed 7 and with two other seeds
- [x] #3 A route that makes no loop with the rest is in the project after the open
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
Seen on main eaf19e887e69df by the reviewer (2026-12-24) with the input of this ticket. A musician meets it with a part left out and a loop through groups: one route goes, :w and :e!, and a group is still not back. The message names it, the files keep it, and the song opens.

Merged on main (2026-12-24). Merge checks, the plugin suite and nix flake check pass. ADR 0283. Left: TASK-1037.
<!-- SECTION:NOTES:END -->

---
id: TASK-775
title: Enter on a clip opens the piano roll in under 20 M instructions
status: Done
assignee: []
created_date: '2026-12-12T21:46:00Z'
updated_date: '2026-12-15T22:54:00Z'
labels:
  - agent:builder
  - terminal-first
  - performance
milestone: m-25
dependencies: []
references:
  - .orchestrator/reports/TASK-650-step6c2.md
priority: medium
ordinal: 1030000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From TASK-650 AC2 (12-12). Release keys bench: main 53.9 M, after TASK-650 38.9 M. The rest (layers profile): ex_names_set 7.1 M, the kernel paint 8.0 M (with the read of the notes behind on a new window), Rust outside Lua calls 7.2 M, the Lua of the action, screen and layout about 10 M. Review notes: pianoroll.tl kernel_roll computes the own keys before its early returns, so a declined frame reads the own notes twice; roll_paint.rs note_label builds the whole description of an articulation for each note and frame (add articulation::tag); paw.attr.describe is one kernel call for each note on the Lua paths (query.tl, pianoroll.tl).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Release keys bench: Enter on a clip under 20 M instructions, with the spread of 3 runs
- [x] #2 Enter keeps 0 clip_played, 0 clip_list and 0 render; j and l in the roll stay within 29 M and 26 M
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
12-15 PO: start after TASK-762 is on main (both change the piano roll open and motion code).

Report in: Enter 21.4 M (21.7/21.4/21.2) on the branch, main 31.2 M median; j 11.4 M, l 12.6 M; 0 render, clip_played, clip_list. AC1 (under 20 M) not met. Sent back: revert the global LuaJIT threshold change (843), measure again. Follow-ups 844 (Highlights hash), 845 (paw.limit.named calls).

Merged. Enter on a clip 25.2 M (28.4/25.2/25.0), main 31.2 M (43 M when the full name sync fell in the turn). j 12.1 M, l 12.4 M; 36 keys 1128.1 to 1063.0 M. AC1 (under 20 M) not met: the rest goes to 846. ADR 0182 accepted.
<!-- SECTION:NOTES:END -->

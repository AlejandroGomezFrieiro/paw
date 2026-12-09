---
id: TASK-731
title: 'The mixer: a move costs 1 M instructions'
status: Done
assignee: []
created_date: '2026-12-08T23:56:00Z'
updated_date: '2026-12-09T16:13:00Z'
labels:
  - agent:builder
milestone: m-23
dependencies:
  - TASK-651
ordinal: 999000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From TASK-651. A j in the mixer costs 3.4 M warm instructions on the kernel path (6.7 M on the Lua path before). The move frame still runs view:moved in Lua (counts(), describe_row, the kernel_window table), and it repaints every strip. Measure the Lua part and the Rust part, then repaint only the strips whose cursor changed, draw the title bar in Rust, and move what view:moved does into the kernel.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 j and l in the mixer: under 1.5 M warm instructions, with the spread on the shared machine
- [ ] #2 The Lua part of a move is 0 calls (kernel call count)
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
12-09 split of a j (kernel thread, user space, 16 parts, mixer alone): whole 2.90 M; Rust part (mixer_moved decode, paint, result) 0.23 M (8%); Lua view:moved 1.38 M (48%: counts(), describe_row, the title bar, the kernel_window table); the rest 1.29 M (44%: kernel motion, frame loop, scene). The earlier 3.4 M counted all threads. First move the Lua part of moved to Rust, then the plumbing.

On main in merge bd13414089cfb2 (2026-12-09), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

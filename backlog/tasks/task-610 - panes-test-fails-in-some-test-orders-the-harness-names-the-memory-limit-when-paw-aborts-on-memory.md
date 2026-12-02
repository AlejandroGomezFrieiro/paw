---
id: TASK-610
title: >-
  panes test fails in some test orders; the harness names the memory limit when
  paw aborts on memory
status: Done
assignee: []
created_date: '2026-12-02T13:44:00Z'
updated_date: '2026-12-02T14:36:00Z'
labels:
  - agent:worker
milestone: m-24
dependencies: []
priority: high
ordinal: 878000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Release gate run 2 (12-02), suite --shuffle 202: tests/panes.lua "panes: a press gives a pane the keyboard, and a border dragged gives it a size" failed at tests/panes.lua:136 (ten rows high: 350). Also: the harness message of TASK-603 (paw ran out of memory: the limit ...) does not show, because ran_out_of_memory reads the stdout file and Rust prints memory allocation of N bytes failed to stderr.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The panes test passes in seed 202 and 10 other seeds, with the cause fixed (the test makes the state it reads, or a product fix)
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
On main in merge 7a488e4aef3a8 (2026-12-02), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

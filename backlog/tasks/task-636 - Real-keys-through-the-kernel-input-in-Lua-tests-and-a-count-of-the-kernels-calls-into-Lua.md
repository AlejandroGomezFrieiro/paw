---
id: TASK-636
title: >-
  Real keys through the kernel input in Lua tests, and a count of the kernel's
  calls into Lua
status: Done
assignee: []
created_date: '2026-12-06T07:58:00Z'
updated_date: '2026-12-06T10:44:00Z'
labels:
  - agent:builder
milestone: m-23
dependencies: []
priority: high
ordinal: 904000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
D0 of the plan of TASK-617 (ADR 0127, Rust draws and Lua describes). Size S. Read architecture/decisions/0127-rust-draws-and-lua-describes.md and the plan in TASK-617's notes. Guards are count tests with D0 (T.input, paw.api.kernel_calls); a bench row is an extra check, never time in a test.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 `T.input(keys)` sends keys through `Reactor::input` as the terminal does and returns when their turns end. `paw.api.kernel_calls()` counts the calls into `paw._kernel` by name (key, render, render_live, close_turn, timer) and the events delivered. The report proposes the text for the skill `lua-testing`.
- [ ] #2 Guard: `T.input("j")` on main: key +1, render +1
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
On main in merge b81ec92704a2c (2026-12-06), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

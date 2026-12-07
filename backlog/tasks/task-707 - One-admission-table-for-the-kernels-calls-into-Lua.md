---
id: TASK-707
title: One admission table for the kernel's calls into Lua
status: Done
assignee: []
created_date: '2026-12-07T19:19:00Z'
updated_date: '2026-12-07T21:35:00Z'
labels:
  - agent:builder
milestone: m-23
dependencies: []
priority: high
ordinal: 975000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the architecture review of 12-07. The 22 K.* entry points of runtime/lua/paw/init.lua each pick their own guard of the Lua heap cap (limit.typed, limit.reserve, limit.guard, or none), and limit.tl passes the kind of a call through module state (by_key, of_input). The memory cap needed five review rounds, and each fix added a flag at one entry. Make the kind of each kernel entry (input, reserved, guarded, free) one row of a table in Rust; the kernel decides admission before it calls Lua, so a refused call runs no Lua at all; the K.* functions become plain handlers. Lua keeps only the marks of the commands that run in the reserve (:w, :wq, :q...). A proposed ADR amends 0147.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Each kernel entry has one row (name, kind) in Rust; a Rust table test covers each kind against a heap that is under the cap, full, and back under it
- [ ] #2 A Lua test fails when a K.* function has no row in the table
- [ ] #3 limit.tl has no by_key or of_input state and no typed or guard wrapper; init.lua K functions call their handler only
- [ ] #4 The flow tests of the cap (tests/flow.lua) pass unchanged; a refused key runs 0 Lua calls (kernel_calls)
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
12-07: built on task-707 (0fc1585, acb68e5). ADR 0152 proposed. Full suite 221/221, paw-core + paw-mcp 845/845. In review.

On main in merge db78eccf957f3 (2026-12-07), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

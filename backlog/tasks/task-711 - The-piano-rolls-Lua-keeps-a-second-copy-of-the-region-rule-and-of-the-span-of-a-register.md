---
id: TASK-711
title: >-
  The piano roll's Lua keeps a second copy of the region rule and of the span of
  a register
status: Done
assignee: []
created_date: '2026-12-08T06:10:00Z'
updated_date: '2026-12-08T17:18:00Z'
labels:
  - agent:worker
milestone: m-23
dependencies: []
ordinal: 979000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the review of the roll note rules in Rust. R.inside in runtime/lua/paw/edit.tl is a Lua copy of the region rule that session/roll_notes.rs owns; the musicops extension calls it (keys.lua). The span of a pieces register is computed on the typed Held in roll_notes.rs and on the Value in paste.rs. Make R.inside call paw.api.roll_notes, and compute the span in one place.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 R.inside gives its answer from the kernel; no Lua region rule is left
- [ ] #2 One function computes the span of a pieces register
- [ ] #3 The musicops tests pass unchanged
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
On main in merge 0341e1ee7319f (2026-12-08), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

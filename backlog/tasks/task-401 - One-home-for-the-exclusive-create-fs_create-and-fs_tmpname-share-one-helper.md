---
id: TASK-401
title: 'One home for the exclusive create: fs_create and fs_tmpname share one helper'
status: Done
assignee: []
created_date: '2026-11-26T21:31:00Z'
updated_date: '2026-12-02T06:54:00Z'
labels:
  - rust
  - api
  - agent:worker
milestone: m-6
dependencies:
  - TASK-359
references:
  - crates/paw-core/src/fs_api.rs
  - crates/paw-core/src/api/system.rs
priority: low
ordinal: 700000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The review of the tmpname change found two places that make a file with OpenOptions::create_new: fs_create in crates/paw-core/src/fs_api.rs and the new fs_tmpname (make_tmpname) in crates/paw-core/src/api/system.rs. Move the exclusive create and its error message (path and OS reason) into one function that both use, so a fix of one is a fix of both. The Lua faces and their messages stay the same.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 fs_create and fs_tmpname call one function for the exclusive create, and no other code in crates/paw-core calls create_new for a file
- [ ] #2 The existing tests of fs_create and paw.util.tmpname pass without a change of their expected messages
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
2026-12-02: worker spawned.

2026-12-02: done on branch task-401-exclusive-create-helper (553434c): fs_api::create_exclusive, used by Files::create and tmpname::make_in; tmpname.rs off the writes allow-list; unit test in a TempDir. Spot-checked; merge with TASK-579.

On main in merge 532cd2f41821d (2026-12-02), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

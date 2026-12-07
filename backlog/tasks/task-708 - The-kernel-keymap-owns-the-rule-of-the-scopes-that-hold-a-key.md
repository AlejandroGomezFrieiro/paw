---
id: TASK-708
title: The kernel keymap owns the rule of the scopes that hold a key
status: Done
assignee: []
created_date: '2026-12-07T19:19:00Z'
updated_date: '2026-12-07T22:29:00Z'
labels:
  - agent:worker
milestone: m-23
dependencies: []
ordinal: 976000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the architecture review of 12-07. The rule 'a scope inside the view holds this key' is written twice with the same index offset: crates/paw-core/src/keymap/seats.rs:350 (fn held, scopes.len() - 2) and runtime/lua/paw/keymap.tl:1753 (held, #list - 2), used for Esc and insert_held. Make the kernel keymap the one owner: Lua asks paw.api (held(mode, key)) and keeps no copy. Start after step 2 of the row map (TASK-702) merges: it changes keymap/seats.rs.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 keymap.tl has no scope loop of its own for held; it calls the kernel
- [ ] #2 A Rust table test covers held for each scope order (a view scope, a hint scope, an insert scope)
- [ ] #3 Esc in a hint over the arrange view and insert_held work by real keys, as today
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
On main in merge 0bf7a4a0a934b (2026-12-08), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

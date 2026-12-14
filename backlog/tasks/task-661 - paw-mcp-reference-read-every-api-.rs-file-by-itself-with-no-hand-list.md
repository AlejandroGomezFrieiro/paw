---
id: TASK-661
title: 'paw-mcp reference: read every api/*.rs file by itself, with no hand list'
status: Done
assignee: []
created_date: '2026-12-06T12:37:00Z'
updated_date: '2026-12-14T22:56:00Z'
labels:
  - agent:worker
milestone: m-24
dependencies: []
ordinal: 929000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Twice on 12-06 a merge failed because a new crates/paw-core/src/api/*.rs file (frame.rs, view_state.rs) was missing from the hand list API in crates/paw-mcp/src/reference.rs; the test every_file_of_the_api_is_read caught it only in the merge check, because builders run the tests of their own crates. The same hand list pattern is the areas array of api::signatures in crates/paw-core/src/api/mod.rs (its length is changed by hand at each new area). Make paw-mcp's build script list the api folder and embed every file (build.rs with include_str in generated code, rerun-if-changed on the folder), and make the areas a list the compiler checks without a hand length (a slice, or a macro that declares the module, its install and its signatures in one place).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Adding an api/*.rs area needs no edit in paw-mcp and no array length edit; the reference test still proves every file is read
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
12-15 merged: crates/paw-mcp/build.rs embeds every file of the api folder (rerun-if-changed); the hand list is gone; a scratch api file needed no other edit. api::signatures was already a slice with no hand length. WAVE-COMMON line about the hand list removed.
<!-- SECTION:NOTES:END -->

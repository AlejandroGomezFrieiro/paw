---
id: TASK-853
title: 'paw-model 7: the crate paw-model, and its wasm32 check in the flake'
status: Done
assignee: []
created_date: '2026-12-16T02:13:00Z'
updated_date: '2026-12-16T09:05:00Z'
labels:
  - agent:builder
  - refactor
milestone: m-22
dependencies:
  - TASK-852
priority: high
ordinal: 1108000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Make the crate paw-model; paw-core re-exports it as crate::model (pub use paw_model::model keeps the 739 paths in 273 files). Review about 600 pub(crate) items for pub. Add the flake check for wasm32. This closes AC 1 and 2 of 95.3. Size M.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 paw-model builds with cargo check --target wasm32-unknown-unknown in a flake check, and the Rust tests of edits and undo run in paw-model without an engine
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
Report in: crates/paw-model holds model, document, history, edits, attr_map, clipfile, events; paw-core re-exports them. pub(crate) 1166 -> 296, raised only by compile errors. Fixtures under feature test-support. tools/wasmcheck.sh and flake check wasm (replaces scene-wasm). nextest 1314; paw-model alone 284; suite 235. Flake check on the branch, then the merge queue.

Merged (3eb573e). crates/paw-model holds model, document, history, edits, attr_map, clipfile, events; paw-core re-exports them. pub(crate) 1166 -> 296. Fixtures under feature test-support. tools/wasmcheck.sh and flake check wasm (replaces scene-wasm); flake check passed on the branch. nextest 1314, paw-model alone 284, suite 235. Architecture: paths moved to crates/paw-model, crate row, picture, key types, Target row removed, PM3 done, 08 wasm text. Skill edits for the owner: rust-testing paths, own-arc-snapshot.md:73, paw-code part 7 wasmcheck.
<!-- SECTION:NOTES:END -->

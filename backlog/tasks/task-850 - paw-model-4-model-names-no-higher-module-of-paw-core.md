---
id: TASK-850
title: 'paw-model 4: model/ names no higher module of paw-core'
status: Done
assignee: []
created_date: '2026-12-16T02:13:00Z'
updated_date: '2026-12-16T03:31:00Z'
labels:
  - agent:builder
  - refactor
milestone: m-22
dependencies: []
priority: high
ordinal: 1105000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Move the stretch ranges and Mode, names::free, media::SourceHash, attr_map and edits::AudioEdit into model or paw-types, so that crates/paw-core/src/model/ imports nothing above it. Size S to M.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 No file under crates/paw-core/src/model/ names a module of paw-core outside model (the ast-grep rule model-names-higher-layer passes with no exception), and the suite passes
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
Report in: commit 31f21eea. The model names no crate:: path outside model; the rule model-names-higher-layer is stricter and passes with no exception. StretchMode, SourceHash, AudioEdit and AttrMap move into model; names moves to paw-types; the undo proptest moves to history/props.rs; crate::props::config gives way to paw_test_support::proptest_config. nextest 1131 passed; suite 232 passed. In the merge queue.

Merged. Architecture 05, 11, 13 updated. Skill lines (rust-testing 188, 197, 200-204; lua-testing 409) go to the owner.
<!-- SECTION:NOTES:END -->

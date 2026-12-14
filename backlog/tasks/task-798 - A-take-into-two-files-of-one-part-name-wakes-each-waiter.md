---
id: TASK-798
title: A take into two files of one part name wakes each waiter
status: Done
assignee: []
created_date: '2026-12-13T22:44:00Z'
updated_date: '2026-12-14T01:57:00Z'
labels:
  - agent:builder
  - bug
  - flake
  - kernel
milestone: m-24
dependencies: []
priority: high
ordinal: 1053000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found 12-14 by the CI work (release build, suite shuffle seed 3): tests/project_folder.lua 'two armed parts of one name record a take each, into two files' failed with '1 missed wakes'; it did not repeat in 15 runs alone. Suspect the RINGING kinds in crates/paw-core/src/doorbell.rs (the safety-copy kind is new). Find the wake that is missed (a Rust test that orders the two rings), fix it.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The cause is named with file:line and a Rust test reproduces the missed wake without timing
- [ ] #2 The suite under release seed 3 passes 5 times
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
12-14 review: cause FILES in Woken::RINGING (bit set only by the wait); fix removes it; deterministic Rust test. Trade-off: a watch whose descriptor never joins the poll is no longer caught by the missed-wake check (a start-up error of the watch).

12-14: merged (merge check all passed).
<!-- SECTION:NOTES:END -->

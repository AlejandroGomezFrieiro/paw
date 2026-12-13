---
id: TASK-795
title: A device's meter starts at silence when it takes an engine slot
status: Done
assignee: []
created_date: '2026-12-13T21:40:00Z'
updated_date: '2026-12-13T23:13:00Z'
labels:
  - agent:worker
  - bug
  - engine
milestone: m-24
dependencies: []
priority: medium
ordinal: 1050000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found 12-13 (suite seed 629303): chain_meters (crates/paw-core/src/session/engine.rs) reads the peak of a device's engine slot; a reused slot keeps the old device's peak until the new device runs a block, so a new device shows a level it never made. Tests worked around it with T.next_block (tests/device_graph_keys.lua). Reset the slot's peak when a device takes it; the test's next_block line goes again; a Rust test proves a new device in a reused slot reads silence.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A new device in a reused slot reads silence before its first block (Rust test)
- [ ] #2 The next_block workaround in tests/device_graph_keys.lua is removed and that part passes under seed 629303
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
12-13: done on the 629 branch (the stale peak broke a second test of device_graph_keys in the merge check).

12-13 review: reset on send of RemoveDevice; a live engine can write the old peak once more before it applies the removal (one block, then the new device writes its own). Accepted.

12-14: merged with the 629 branch.
<!-- SECTION:NOTES:END -->

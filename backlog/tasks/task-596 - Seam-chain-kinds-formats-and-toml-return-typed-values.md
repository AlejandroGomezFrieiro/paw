---
id: TASK-596
title: 'Seam: chain, kinds, formats and toml return typed values'
status: To Do
assignee: []
created_date: '2026-12-02T07:44:00Z'
updated_date: '2026-12-13T13:31:00Z'
labels:
  - agent:builder
  - architecture
milestone: m-18
dependencies: []
ordinal: 864000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The pattern of TASK-561 and TASK-562 (ADR 0118): each function of the area in a functions! block with Rust types and schemas, its hand records out of types.tl, api.d.tl the same shape for callers. kinds needs JsonSchema on the modifier types and on StreamType in paw-types.
<!-- SECTION:DESCRIPTION:END -->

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
Parked 12-02 until after the first release. Unfinished work: WIP commit 2c1f99bc on branch task-596-seam-chain-kinds-formats-toml.

12-13 owner: m-22 keeps only the work of the API lock; this moves to m-18 unless it blocks a contract change.
<!-- SECTION:NOTES:END -->

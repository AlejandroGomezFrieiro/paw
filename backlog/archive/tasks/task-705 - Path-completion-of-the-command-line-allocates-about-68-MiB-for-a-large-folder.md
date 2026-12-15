---
id: TASK-705
title: Path completion of the command line allocates about 68 MiB for a large folder
status: To Do
assignee: []
created_date: '2026-12-07T15:37:00Z'
updated_date: '2026-12-15T01:01:00Z'
labels:
  - agent:worker
  - terminal-first
milestone: m-25
dependencies: []
priority: medium
ordinal: 675
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found 12-07 by the work on the Lua memory cap: one '/' typed in ':w /tmp/' makes about 68 MiB of Lua garbage, because the completion lists the folder as it types. While the heap is full the command line no longer completes as you type, but the cost is there in normal use too.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Typing a path in a folder of 10000 entries allocates under 4 MiB per key (lua_heap counts); completion lists lazily or in Rust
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
12-15 PO: merged into TASK-687 as its AC4. Archived.
<!-- SECTION:NOTES:END -->

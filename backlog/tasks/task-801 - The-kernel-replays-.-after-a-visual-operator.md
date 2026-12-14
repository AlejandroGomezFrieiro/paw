---
id: TASK-801
title: The kernel replays '.' after a visual operator
status: To Do
assignee: []
created_date: '2026-12-14T03:15:00Z'
labels:
  - agent:worker
  - keymap
  - perf
milestone: m-18
dependencies: []
priority: low
ordinal: 1056000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the TASK-756 review (12-14): the kernel keeps the change of a visual operator (Registers.offered, api.change_get), but the replay of '.' after it still runs in Lua and costs one key call. Move the replay into the kernel (crates/paw-core/src/keymap, api/keymap.rs) so '.' after Vjd or vjd runs with 0 key calls; the parity rows of tests/kernel_calls.lua show it.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 '.' after a visual d or c runs in the kernel with 0 key calls and the same result as today (parity rows)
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

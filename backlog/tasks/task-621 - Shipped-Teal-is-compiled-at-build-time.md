---
id: TASK-621
title: Shipped Teal is compiled at build time
status: In Progress
assignee: []
created_date: '2026-12-02T19:09:00Z'
updated_date: '2026-12-15T08:44:00Z'
labels:
  - agent:builder
milestone: m-24
dependencies:
  - TASK-617
priority: medium
ordinal: 889000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
ADR 0125 point 1 (TASK-615). Waits for TASK-617's language decision (Luau or LuaJIT+Teal): do not start before it.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 After the load of each shipped extension, package.loaded.tl is nil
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
12-15: the language question of TASK-617 is settled by accepted ADR 0128 (the shell stays on LuaJIT and Teal; Luau is not adopted now). This ticket can start.
<!-- SECTION:NOTES:END -->

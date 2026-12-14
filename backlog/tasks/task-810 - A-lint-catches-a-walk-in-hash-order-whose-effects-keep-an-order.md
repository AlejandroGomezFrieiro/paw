---
id: TASK-810
title: A lint catches a walk in hash order whose effects keep an order
status: To Do
assignee: []
created_date: '2026-12-14T14:26:00Z'
labels:
  - agent:worker
  - determinism
  - lint
milestone: m-18
dependencies: []
priority: low
ordinal: 1065000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Follow-up of the hash-order audit (12-14). The audit read each HashMap/HashSet walk by hand, and the Lua pairs loops by a heuristic scan. Nothing stops a new one. Add a check: clippy::iter_over_hash_type (or disallowed-methods) on paw-core and paw-engine with a reasoned allow for each safe site, and an ast-grep rule for Lua/Teal pairs loops that append to a list or call out, with an allow-list.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A new walk of a HashMap in paw-core that is not on the allow-list fails the lint, and a pairs loop that appends to a list fails the Lua rule, each shown by a test case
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

---
id: TASK-549
title: One project builder for tests instead of local setup helpers
status: Done
assignee: []
created_date: '2026-12-01T11:06:00Z'
updated_date: '2026-12-01T19:01:00Z'
labels:
  - agent:worker
  - tests
milestone: m-21
dependencies: []
priority: medium
ordinal: 817000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
60 files in tests/ define their own local fresh/start/home helpers; T.start() is called 201 times and T.fresh() 71 times; the part rule is written twice (tests/suite.lua:1127 and tests/harness/src/lib.rs:244). Add one project builder to the harness: a short table of parts, lanes and clips gives a fresh session in that state. Move the local helpers to it, and keep the part rule in one place.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A builder in the harness makes a project from a short description; lua-testing skill text that names test setup is listed for the orchestrator (.claude is read-only for agents)
- [ ] #2 The local fresh/start/home helpers of tests/ are replaced by the builder or by T.fresh, or each one that stays has a reason
- [ ] #3 The part rule exists once
- [ ] #4 No test loses what it checks; the suite passes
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
2026-12-01: started.

2026-12-01: reported (partial: full suite not run by the worker; the merge check runs it). tests/tools/project.lua behind T.start(spec); 41 local start helpers moved; the rest keep a reason. The part rule (test-suite parts, not music parts) stays in two places: the Rust harness lists parts before any paw runs; tests/runner.lua guards their agreement (accepted). Review running.

2026-12-01: review: send back. nest.lua lost its engine restart; report file empty; builder tests thin (reset after, engine table, hide, setup order). AC #3: the part rule staying in two places is accepted (orchestrator).

2026-12-01: fix 7cf9760 (nest engine restart, builder tests, report). Orchestrator: merge; the merge check runs the full suite. Queued after 545.

On main in merge 192d9424681c1 (2026-12-01), set Done by tools/board-sync.sh.

On main in merge 192d9424681c.
<!-- SECTION:NOTES:END -->

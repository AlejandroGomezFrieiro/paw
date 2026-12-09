---
id: TASK-729
title: tests/api_boundary.lua fills the Lua heap when a branch adds paw.api functions
status: To Do
assignee: []
created_date: '2026-12-08T23:07:00Z'
labels:
  - agent:worker
milestone: m-24
dependencies: []
ordinal: 997000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Two branches that add paw.api functions (the Ex and command line reader, the mixer in Rust) make tests/api_boundary.lua time out at 300 s with 'the Lua heap is full'. Main passes. Find the cause: the walk may keep what each call returns, or its cost may grow with the count of functions, so that main is already near the limit. Fix the cause in the test or in the API, not the limit.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The peak heap of tests/api_boundary.lua on main is measured and in the report, with the cost for each function
- [ ] #2 The part passes with the branches task-653-text-and-ex-in-rust and task-651-mixer-in-rust merged in a scratch tree
- [ ] #3 The peak heap does not grow with the count of paw.api functions beyond a bound that the report gives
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

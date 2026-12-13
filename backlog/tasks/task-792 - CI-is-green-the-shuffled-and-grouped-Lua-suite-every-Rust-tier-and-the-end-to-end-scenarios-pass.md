---
id: TASK-792
title: >-
  CI is green: the shuffled and grouped Lua suite, every Rust tier, and the
  end-to-end scenarios pass
status: To Do
assignee: []
created_date: '2026-12-13T18:23:00Z'
labels:
  - agent:worker
  - tests
  - ci
milestone: m-24
dependencies: []
priority: high
ordinal: 1047000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Owner 12-13: the CI keeps failing. Since 11-30 every push fails 'CI / Lua suite (dev, 2 parts at a time, shuffled)', and every night 'Extended tests' fails: Lua suite (release, shuffle), Lua suite (release, grouped), Rust tests (every tier, --run-ignored all), End-to-end scenarios (short). Serial Lua, property tests and Cargo on Linux pass. The pushed main is 37dfd6c (12-10); main has many fixes since. Reproduce each failing job locally on main with the exact command of .github/workflows/ci.yml and extended-tests.yml (seed = a run number, e.g. 1 to 5; PAW_TEST_GROUPS=1 for grouped; nextest --run-ignored all minus midi_ports and the quarantine; tests/tools/e2e.sh --short). Fix each cause where it is (a test that leaves state; a rotted ignored test; an e2e expected output), or quarantine with a ticket only when the fix is larger. The grouped run overlaps TASK-677: take its parts that fail.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Each of the four failing jobs passes locally on main with its CI command; the commands and seeds are in the notes
- [ ] #2 Each failure has its cause named with file:line and fixed, or a quarantine line plus a ticket
- [ ] #3 After the owner pushes, CI and Extended tests are green (the orchestrator checks the run list)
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

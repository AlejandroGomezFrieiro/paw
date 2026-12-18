---
id: TASK-792
title: >-
  CI is green: the shuffled and grouped Lua suite, every Rust tier, and the
  end-to-end scenarios pass
status: In Progress
assignee: []
created_date: '2026-12-13T18:23:00Z'
updated_date: '2026-12-17T23:10:00Z'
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

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
12-13 owner log of the CI Lua job (dev, shuffle seed 13): 223 of 224 passed; the one failure is tests/frontend.lua:261 'an option that two caches read stays heard until the last of them forgets it': no reader left: got 1, want 0 (close_turn of zi is 1 after both watches forget). Likely a reader left by a test before it in the shuffled order of the file. Also in that log: the quarantined stall_ms test passed, so its quarantine line can go (the stall fix merged 12-13).

12-13 orchestrator: tests/tools/suite.sh --shuffle 13 on main (bb1abbd): tests/frontend.lua PASSED (0.96 s). The file did not change since the pushed 37dfd6c, so either a fix since 12-10 elsewhere, or the failure depends on more than the seed (check whether the order of tests inside the file follows the seed; run seed 13 several times). Note: suite.sh took no file filter, it ran all parts; 4 parts killed by my own timeout while waiting for a slot, not failures.

12-14: report in; 3 of 4 jobs fixed locally. e2e short not run (guard: owner/CI only) - checked by CI after the owner pushes. Open flakes: TASK-798 (missed wake), TASK-799 (grouped frontend). Workaround in T.fresh: TASK-797.

12-14: branch merged (dev shuffle, release shuffle, grouped, Rust tiers fixed locally). Stays open until CI is green after the owner's push; e2e short is checked there. Flakes: TASK-798, TASK-799.

12-18: after the 12-17 push, CI Lua suite (dev, shuffled) passes and Cargo on Linux passes. Flake checks was cancelled at 60 min (no failure); limit raised to 150 (07cb26c). Extended tests of 12-17 (on the 12-14 code): Rust every tier exit 100, e2e short exit 1; the token here gets 403 on logs, so the owner reads them. Tonight's run tests the new push.
<!-- SECTION:NOTES:END -->

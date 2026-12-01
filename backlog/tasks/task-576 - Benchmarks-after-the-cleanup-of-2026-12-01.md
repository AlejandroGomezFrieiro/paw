---
id: TASK-576
title: Benchmarks after the cleanup of 2026-12-01
status: To Do
assignee: []
created_date: '2026-12-01T19:02:00Z'
updated_date: '2026-12-01T19:08:00Z'
labels:
  - agent:worker
  - bench
milestone: m-6
dependencies: []
priority: medium
ordinal: 844000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Owner: run the benchmarks after the m-21/m-22 cleanup (jobs seam, event waits, Session modules, generated API, strum, shared helpers). Compare with the last results in bench/RESULTS.md, bench/DAWS.md and bench/profile.md.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 bench/run.sh full matrix on main, REPS=5, results in bench/results and a dated section in bench/RESULTS.md with the change against the last run
- [ ] #2 CPU while playing (bench/daws harness) and key latency (bench/profile) against their last numbers
- [ ] #3 Each number with its spread and the machine load; a regression over the noise is named with its likely cause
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
2026-12-01: blocked: guard-hook refuses cargo build --release for agents, and the only release binary is from 11-26. Needs the owner to build it. Load was 14-18 with three builders: run when the builders are idle.

2026-12-01: owner chose a hook exception: bench/build.sh (8c80adf). Re-spawn when the builders are idle.
<!-- SECTION:NOTES:END -->

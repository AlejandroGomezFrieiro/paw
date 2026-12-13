---
id: TASK-527
title: 'Tests: the live test of job slices fails under load'
status: Done
assignee: []
created_date: '2026-11-30T22:42:00Z'
updated_date: '2026-12-13T10:06:00Z'
labels:
  - agent:worker
  - tests
  - flaky
milestone: m-24
dependencies: []
priority: medium
ordinal: 795000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
tests/live_limits.lua 'a long job runs in slices of at most its time, and a key comes in between' is a live test on the wall clock. It failed once in a full-suite merge run on a loaded machine (2026-12-01) and passed alone. Make it independent of load (the manual clock with a fake busy, or a bound that holds under load), or mark it so the merge check retries it alone.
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
12-06 triage: moved to m-24 (no flaky or order-dependent tests before the release).

12-13 (TASK-714 worker): the test already runs on the manual clock (T.advance_until, commit cae26f3) and has no live flag; no code change needed.
<!-- SECTION:NOTES:END -->

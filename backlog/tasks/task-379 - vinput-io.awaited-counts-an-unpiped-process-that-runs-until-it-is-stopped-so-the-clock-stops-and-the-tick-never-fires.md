---
id: TASK-379
title: >-
  vinput: io.awaited counts an unpiped process that runs until it is stopped, so
  the clock stops and the tick never fires
status: Done
assignee: []
created_date: '2026-11-24T16:08:00Z'
updated_date: '2026-12-01T11:51:00Z'
labels:
  - test
  - agent:worker
milestone: m-6
dependencies: []
priority: medium
ordinal: 587000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found by the stepped-plugins builder. The vinput tracker test is in tests/quarantine.txt with this cause. Fix io.awaited (or the test's process) so a long-running unpiped process does not hold the clock.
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
2026-12-01: agent spawned.

2026-12-01: reported (until_stopped spawn option; vinput out of quarantine, 5 runs). Sent back: skills not loaded, clippy not run, the test waits on the wall clock through a shell sleep loop.

2026-12-01: send-back done: no wall-clock wait (until_stopped is awaited until its first log write and after stop until it ends); skills loaded; clippy clean; full suite and vinput 5x pass. Merge queue after TASK-75.5.

On main in merge f5525b9521f15 (2026-12-01), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

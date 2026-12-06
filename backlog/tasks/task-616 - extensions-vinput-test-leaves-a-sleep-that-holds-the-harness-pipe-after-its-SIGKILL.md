---
id: TASK-616
title: >-
  extensions/vinput test leaves a sleep that holds the harness pipe after its
  SIGKILL
status: Done
assignee: []
created_date: '2026-12-02T17:21:00Z'
updated_date: '2026-12-06T09:42:00Z'
labels:
  - agent:worker
milestone: m-24
dependencies: []
priority: high
ordinal: 884000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found 12-02 in the TASK-615 full run (LEAK-FAIL under load) and explained by its review. tests/tools/run.lua:133-137 and :351-356 wait on wall-clock grace times (1000 and 500 ms), then SIGKILL the fake shell. Its 'sleep 600' is left without a parent and keeps the copy of stderr from the harness (tests/harness/src/lib.rs:352 clears close-on-exec), so nextest's 500 ms leak check fails. Also a race: a TERM between 'sleep 600 &' and 'child=$!' leaves the sleep running.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The fake shell's children end with it (a process group kill, or the shell execs its sleep), with no wall-clock grace that load can exceed
- [ ] #2 The vinput tests pass 50 times beside 12 busy loops with no LEAK-FAIL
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
12-02: agent stopped by the owner's request (only TASK-617 runs). Uncommitted partial work stays in its worktree; the next agent reads it or starts fresh.

On main in merge ed012c4d95d10 (2026-12-06), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

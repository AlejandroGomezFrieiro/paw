---
id: TASK-606
title: The guard against a suite that starts itself moves into the repository
status: Done
assignee: []
created_date: '2026-12-02T10:05:00Z'
updated_date: '2026-12-02T11:57:00Z'
labels:
  - agent:worker
milestone: m-24
dependencies: []
priority: high
ordinal: 874000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The fork bomb of 11-24 restarted the machine 3 times. suite.sh has a PAW_TEST_IN_SUITE guard; the process guard (taskguard.sh) is a local file of the owner. Contributors and CI do not have it.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A test suite run cannot start more than a bounded number of paw processes, with a guard in the repository;A test shows that the guard stops a run that starts itself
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
On main in merge c69a341f06291 (2026-12-02), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

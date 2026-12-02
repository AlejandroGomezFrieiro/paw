---
id: TASK-605
title: >-
  Each known flaky test is fixed or quarantined with a ticket, and a failing
  check blocks a merge
status: Done
assignee: []
created_date: '2026-12-02T10:05:00Z'
updated_date: '2026-12-02T13:11:00Z'
labels:
  - agent:builder
milestone: m-24
dependencies: []
priority: high
ordinal: 873000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Nine merges in 11-29..12-02 were accepted with failing checks named the Rust flake (TASK-456, never quarantined). Load-dependent tests: TASK-456, 480, 600, 513, 381. tests/tools/quarantine.sh exits 0 by design.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Each of TASK-456, 480, 600, 513, 381 is fixed or in tests/quarantine.txt with its ticket;The merge checklist says that a failing check blocks the merge, with no exception for known flakes;The full suite and the Rust gate pass 3 times in shuffled order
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
On main in merge 26bd2e5d83972 (2026-12-02), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

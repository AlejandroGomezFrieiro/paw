---
id: TASK-812
title: A daemon that a suite run starts does not keep the suite lock
status: Done
assignee: []
created_date: '2026-12-14T16:39:00Z'
updated_date: '2026-12-14T17:29:00Z'
labels:
  - agent:worker
  - tests
  - tooling
milestone: m-24
dependencies: []
priority: high
ordinal: 1067000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found 12-14: the suite lock (flock on fd 9 of tests/tools/suite.sh) was held for 30 minutes by the sccache server, which a cargo build of the run started and which inherited fd 9. Each later suite run in that checkout was refused. Close fd 9 for cargo and nextest and all they start.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 After a suite run whose build starts a daemon, the next run in the same checkout takes the lock; a devtools test shows it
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
12-14 merged (orchestrator fix): suite.sh runs cargo and nextest with fd 9 closed; devtools test with a fake cargo that leaves a daemon (fails without the fix).
<!-- SECTION:NOTES:END -->

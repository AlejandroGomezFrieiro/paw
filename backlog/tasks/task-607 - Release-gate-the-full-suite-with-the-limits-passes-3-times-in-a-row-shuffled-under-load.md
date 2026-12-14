---
id: TASK-607
title: >-
  Release gate: the full suite with the limits passes 3 times in a row,
  shuffled, under load
status: Done
assignee: []
created_date: '2026-12-02T10:05:00Z'
updated_date: '2026-12-14T10:44:00Z'
labels:
  - agent:worker
milestone: m-24
dependencies:
  - TASK-629
priority: high
ordinal: 875000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The owner, 12-02: a release cannot happen while testing is not robust. This ticket is the check of the milestone.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 tests/tools/suite.sh --shuffle passes 3 runs in a row with the memory cap and the time limit, beside a build;The Rust gate profile passes 3 runs in a row;No test is in quarantine without an open ticket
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
12-02: the release check runs after TASK-629 (lower suite limits), on the bounded Lua memory and time of TASK-615.

12-13 PO pass: no agent runs it; back to To Do until 629 lands.

12-14 at 14780ef: suite --shuffle 6071/6072/6073 beside a workspace build: 225/225 each (188-194 s), no FAIL/TIMEOUT/LEAK/HEAVY. nextest --profile gate x3: 1606 passed, 5 skipped (release-tier/hardware ignores). Quarantine empty. Evidence in the 607 report.
<!-- SECTION:NOTES:END -->

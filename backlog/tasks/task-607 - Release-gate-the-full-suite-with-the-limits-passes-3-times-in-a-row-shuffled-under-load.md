---
id: TASK-607
title: >-
  Release gate: the full suite with the limits passes 3 times in a row,
  shuffled, under load
status: In Progress
assignee: []
created_date: '2026-12-02T10:05:00Z'
updated_date: '2026-12-02T16:00:00Z'
labels:
  - agent:worker
milestone: m-24
dependencies: []
priority: high
ordinal: 875000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The owner, 12-02: a release cannot happen while testing is not robust. This ticket is the check of the milestone.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 tests/tools/suite.sh --shuffle passes 3 runs in a row with the memory cap and the time limit, beside a build;The Rust gate profile passes 3 runs in a row;No test is in quarantine without an open ticket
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
12-02: the release check waits for the design of TASK-615 (bounded memory and time for Lua) and its first tickets. Owner: solve the design cause, not the symptoms.
<!-- SECTION:NOTES:END -->

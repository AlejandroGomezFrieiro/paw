---
id: TASK-338
title: The outs split plays the device's output pairs
status: To Do
assignee: []
created_date: '2026-11-23T23:40:00Z'
updated_date: '2026-12-13T13:30:00Z'
labels:
  - agent:builder
milestone: m-26
dependencies:
  - TASK-280
priority: low
ordinal: 687000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From G2 (TASK-280). The outs split now plays its first branch with a warning. Play each output pair of the device on its branch (before MX turns them into strip ports, G8b TASK-308).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A device with two output pairs in an outs split sends each pair to its branch (engine test)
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
12-13 owner: m-18 split; far work moves to m-26 (Leaves).
<!-- SECTION:NOTES:END -->

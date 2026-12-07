---
id: TASK-686
title: The kernel keeps the operator in the piano roll
status: Done
assignee: []
created_date: '2026-12-07T04:08:00Z'
updated_date: '2026-12-07T13:51:00Z'
labels:
  - agent:builder
milestone: m-23
dependencies:
  - TASK-642
  - TASK-650
ordinal: 954000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the Rust operators (ADR 0139): the kernel keeps the operator state in the arrange view only; the piano roll waits for its Rust painter.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 dj on notes in the roll: 0 key calls; u restores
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
12-07: absorbed by TASK-650 (the piano roll in Rust).
<!-- SECTION:NOTES:END -->

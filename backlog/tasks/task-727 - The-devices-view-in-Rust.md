---
id: TASK-727
title: The devices view in Rust
status: To Do
assignee: []
created_date: '2026-12-08T21:03:00Z'
updated_date: '2026-12-13T08:47:00Z'
labels:
  - agent:builder
milestone: m-18
dependencies:
  - TASK-651
ordinal: 995000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The devices half of D9 (ADR 0127). TASK-652 was folded into TASK-651, whose brief is the mixer only. The devices view is drawn from its description, by the model of the mixer of TASK-651.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 j k h l in the devices view: 0 key, 0 render
- [ ] #2 A Rust test: a change of one parameter paints one row
- [ ] #3 The golden screens and the tests of devices_keys stay the same
- [ ] #4 Bench: a new row 'j in devices' under 1 M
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
12-13 owner: moved out of m-23 to after m-25 (stability first).
<!-- SECTION:NOTES:END -->

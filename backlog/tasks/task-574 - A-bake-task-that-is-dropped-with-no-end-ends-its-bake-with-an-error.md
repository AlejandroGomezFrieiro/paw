---
id: TASK-574
title: A bake task that is dropped with no end ends its bake with an error
status: Done
assignee: []
created_date: '2026-12-01T18:03:00Z'
updated_date: '2026-12-13T18:06:00Z'
labels:
  - agent:builder
  - bug
milestone: m-25
dependencies: []
priority: low
ordinal: 842000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Follow-up of TASK-550: bake_render_wait waits with no limit; a bake whose work panics or drops its Task without Task::end blocks the wait. Make a dropped Task end its bake with an error (Drop on the task), so every wait ends.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A test drops a Task with no end and the wait ends with an error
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
2026-12-01 PO: covers the open part of the old TASK-539 (a wait with no limit).

12-13 owner: moved into m-25 by the stability audit.

12-13: fix 3e5e390: Drop on Task ends a bake that did not end with an error that names it (panic: internal error; else stopped before it finished); 2 Rust tests, 2 mutations. Worker skipped the skills and the full gate/suite: orchestrator reviewed the diff; merge check runs the gate and suite.

12-13: merged (orchestrator review, merge check all passed).
<!-- SECTION:NOTES:END -->

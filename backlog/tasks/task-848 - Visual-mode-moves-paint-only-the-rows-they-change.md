---
id: TASK-848
title: Visual-mode moves paint only the rows they change
status: To Do
assignee: []
created_date: '2026-12-16T00:24:00Z'
updated_date: '2026-12-22T07:25:00Z'
labels:
  - agent:builder
  - performance
milestone: m-18
dependencies:
  - TASK-847
priority: medium
ordinal: 1103000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Visual-mode moves are still whole frames, 12.2 M instructions on the large song. Move them into the kernel's move frame (ADR 0183), with the selection bands drawn only on the changed rows.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A visual-mode move on the large song costs under 5 M instructions (layers bench, 3 runs), and the seeded walk test with visual ranges matches a whole frame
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
2026-12-22: after the first release. The reviews point to faults and not to speed.
<!-- SECTION:NOTES:END -->

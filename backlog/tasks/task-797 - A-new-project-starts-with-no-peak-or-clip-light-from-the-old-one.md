---
id: TASK-797
title: A new project starts with no peak or clip light from the old one
status: Done
assignee: []
created_date: '2026-12-13T22:44:00Z'
updated_date: '2026-12-14T02:49:00Z'
labels:
  - agent:worker
  - bug
  - ui
milestone: m-24
dependencies: []
priority: low
ordinal: 1052000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found 12-14 by the CI work: a new project reuses part ids, and the screen keeps a held peak and a clip light per part id (paw.draw), so a part of the new project can show the old part's clip light. The test runner clears them in T.fresh (tests/suite.lua) as a workaround. Clear them in the product when a project is opened or made new; remove the clear from T.fresh; a test with real keys: clip a part, :new, the new part shows no clip light.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 After a new or opened project no part shows a peak or clip light it did not make (test with real keys)
- [ ] #2 T.fresh no longer clears peaks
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
12-14: merged (merge check all passed). Held peaks also reset at play start.
<!-- SECTION:NOTES:END -->

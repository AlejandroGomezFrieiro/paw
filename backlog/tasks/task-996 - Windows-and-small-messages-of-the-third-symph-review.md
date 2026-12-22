---
id: TASK-996
title: Windows and small messages of the third symph review
status: To Do
assignee: []
created_date: '2026-12-22T00:01:00Z'
labels:
  - bug
  - agent:worker
  - ux
milestone: m-25
dependencies: []
priority: medium
ordinal: 1268000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The steps are in the third symph review (2026-12-22), section 4, items 13, 18 and 19. The items of the sampler and of exports are in their own tickets.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 :only and <C-w>o give the window the whole screen from a saved layout with a narrow column
- [ ] #2 The list of <Space>mx closes with q
- [ ] #3 paw ctl list shows a paw that runs with --listen
- [ ] #4 K does not say sounds D1 for a note that the instrument does not play
- [ ] #5 Each other small message of item 19 is repaired, or the report says why not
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

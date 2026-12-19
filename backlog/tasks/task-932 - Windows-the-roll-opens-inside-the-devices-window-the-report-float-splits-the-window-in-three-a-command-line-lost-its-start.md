---
id: TASK-932
title: >-
  Windows: the roll opens inside the devices window, the report float splits the
  window in three, a command line lost its start
status: In Progress
assignee: []
created_date: '2026-12-18T21:36:00Z'
updated_date: '2026-12-19T08:19:00Z'
labels:
  - agent:builder
  - windows
  - bug
milestone: m-25
dependencies: []
priority: medium
ordinal: 1204000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Second evaluation, sessions 16, 18, 19. (1) After work in the devices panel the piano roll opened inside the devices window and zw no longer went back (:b arrange and Ctrl-w o fixed it). (2) <Space>mr opened the report in a float over three copies of the arrange view: it split the window. (3) :t44 and :89 typed in the devices panel kept the keys in the devices panel; the next Enter opened the inspector (see the ticket of focus between panels). (4) While the utau engine rendered, ':e paw://parts' ran as '//parts': not a command: the start of the line was lost.
<!-- SECTION:DESCRIPTION:END -->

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

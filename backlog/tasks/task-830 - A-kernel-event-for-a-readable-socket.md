---
id: TASK-830
title: A kernel event for a readable socket
status: To Do
assignee: []
created_date: '2026-12-15T02:26:00Z'
labels:
  - agent:builder
  - performance
  - engine
milestone: m-18
dependencies: []
priority: low
ordinal: 1085000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The utau link reads its socket on a 25 ms timer while the engine runs, because paw.api has no event for data on a socket. Add a generic event (a socket that becomes readable wakes a turn and calls its Lua callback), and use it in utau. Core stays generic. ADR 0174 lists this poll as the last timer at rest.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 With the utau engine linked and idle, no timer fires; a test with a socket pair proves the callback runs when data arrives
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

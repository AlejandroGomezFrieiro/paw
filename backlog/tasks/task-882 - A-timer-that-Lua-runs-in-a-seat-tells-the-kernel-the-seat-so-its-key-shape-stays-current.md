---
id: TASK-882
title: >-
  A timer that Lua runs in a seat tells the kernel the seat, so its key shape
  stays current
status: To Do
assignee: []
created_date: '2026-12-18T01:30:00Z'
labels:
  - agent:builder
milestone: m-18
dependencies: []
priority: low
ordinal: 1154000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the fix of the first key of an attached seat (12-18). Lua wraps a timer in paw.seats.within(seat, ...), but the kernel runs the timer in seat 0, so the seat is not in the list of seats in which Lua ran (TurnEnd::lua_ran_in). If the timer changes the view of that seat while the kernel has a key shape, the shape can be stale until the next Lua work in that seat. Possible fix: paw.seats.within tells the kernel the seat. This was true before the fix too.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A test of two seats on the manual clock: a timer that changes the view of seat 1 leaves a current key shape for seat 1 (a count of Lua key calls)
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

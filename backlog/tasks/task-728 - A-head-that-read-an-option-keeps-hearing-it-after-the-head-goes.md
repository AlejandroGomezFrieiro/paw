---
id: TASK-728
title: A head that read an option keeps hearing it after the head goes
status: To Do
assignee: []
created_date: '2026-12-08T21:58:00Z'
labels:
  - agent:worker
milestone: m-18
dependencies: []
ordinal: 996000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The permanent caches of heads.tl and views/mixer_strip.tl keep the option names that they learned. A head that read zoom and was then removed leaves zoom heard, so zi and zo run the Lua part of the end of the turn. Drop the learned names of a head when the head is removed, with paw.events.unhear and Watch:forget.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 After a head that reads zoom is removed, zi and zo give 0 close_turn (kernel call count, real keys)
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

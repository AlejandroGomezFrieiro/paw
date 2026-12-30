---
id: TASK-1041
title: A tempo with a sign changes the tempo by that much, or says what to type
status: To Do
assignee: []
created_date: '2026-12-25T04:33:00Z'
labels:
  - agent:worker
milestone: m-18
dependencies: []
priority: medium
ordinal: 1313000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Seen in a run by a reviewer (2026-12-25), on main: :tempo +1 sets the tempo to 1 bpm. A musician expects one bpm more. Look at the other commands that take a number and have the same trap (:meter, :zoom, volume and pan commands), and at what the page of the command promises.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 :tempo +1 and :tempo -1 change the tempo by one, with a message of the old and the new value and one u, or the command refuses the sign and names the form that works
- [ ] #2 A table shows the other commands with a number and what a sign does there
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

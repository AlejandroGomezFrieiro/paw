---
id: TASK-834
title: The pitch map of the roll takes the time span of a scope
status: To Do
assignee: []
created_date: '2026-12-15T08:05:00Z'
labels:
  - agent:worker
milestone: m-18
dependencies: []
priority: low
ordinal: 1089000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Lua gives the span of a scope to paw.api.roll_move as data, because the pitch map of the kernel checks only parts. in_scope of paw.roll_clips also checks time.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 roll_move needs no span from Lua in a window with a scope, and a test shows the same cursor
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

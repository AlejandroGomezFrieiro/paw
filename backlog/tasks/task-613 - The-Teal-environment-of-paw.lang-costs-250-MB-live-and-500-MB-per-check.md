---
id: TASK-613
title: The Teal environment of paw.lang costs 250 MB live and 500 MB per check
status: Done
assignee: []
created_date: '2026-12-02T14:31:00Z'
updated_date: '2026-12-02T19:09:00Z'
labels:
  - agent:builder
milestone: m-24
dependencies: []
priority: medium
ordinal: 881000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found by TASK-609 (12-02). After the first Teal compile, runtime/lua/paw/lang.tl keeps its environment base for the whole run: about 250 MB of Lua. Each paw.lang.check builds a new environment from runtime/types: about 500 MB of garbage. With the collector pause of 300 these make the base peak of about 2.1 GB of tests/guides_howto.lua and 1.7 GB of tests/teal.lua, and the same cost for a user who checks or loads Teal.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 One environment serves check and compile, or the environment is dropped after use and built again on demand; the choice is explained
- [ ] #2 The live Lua heap after a compile and the garbage of one check are measured before and after (counts, not time)
- [ ] #3 guides_howto and teal parts peak well under 2 GB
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
12-02: absorbed by TASK-615's plan: TASK-619 (declarations), TASK-620 (load without the type environment), then TASK-621 and TASK-622 (wait for TASK-617).
<!-- SECTION:NOTES:END -->

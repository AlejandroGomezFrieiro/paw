---
id: TASK-614
title: A long turn runs with the Lua collector stopped until the turn ends
status: To Do
assignee: []
created_date: '2026-12-02T14:34:00Z'
labels:
  - agent:builder
milestone: m-18
dependencies: []
priority: high
ordinal: 882000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Review of TASK-609 (12-02). The collector job (runtime/lua/paw/collector.tl) stops the LuaJIT collector between its slices, and only the end of a turn (close_turn) or, since TASK-609, a Lua wait starts it again. One long turn after a stopped slice runs with no collection: a key, an Ex command, a control-socket request or an MCP eval that runs paw.lang.check (about 500 MB of garbage each) or compiles a .tl extension. Three checks in one command keep about 1.5 GB. Related: TASK-613.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Inside a turn, the collector is given back when the heap grows past a limit, or the job does not stop it fully; the choice keeps keys fast (instructions per key on the bench do not grow)
- [ ] #2 A test without time: one turn that makes much garbage keeps the heap under a bound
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

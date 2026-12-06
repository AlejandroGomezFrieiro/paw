---
id: TASK-454
title: >-
  apidoc: a parameter named with a Lua keyword makes runtime/types/paw.lua
  invalid Lua
status: Done
assignee: []
created_date: '2026-11-29T18:50:00Z'
updated_date: '2026-12-06T09:15:00Z'
labels:
  - agent:worker
  - bug
  - api
dependencies: []
priority: medium
ordinal: 718000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
tools/apidoc.lua writes the stub `function paw.api.timer_start(ms, repeat, func, idle) end` (runtime/types/paw.lua, about line 13255). `repeat` is a Lua keyword, so lua-language-server reports a syntax error in the stub that the editors of users load. Make the generator rename a parameter that is a Lua keyword (for example `repeat_`, in the @param line too), and add a check to `apidoc.lua check` that the stub file parses (luajit loadfile). Found by the lua-language-server plugin on 2026-11-29.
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

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
12-06 triage: fixed. The parameter is now repeat_ (runtime/types/paw/api.d.tl timer_start), and runtime/types/paw.lua no longer exists (ADR 0115).
<!-- SECTION:NOTES:END -->

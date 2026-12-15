---
id: TASK-838
title: tools/apidoc declarations load the Teal compiler through a paw lang verb
status: To Do
assignee: []
created_date: '2026-12-15T17:31:00Z'
labels:
  - agent:worker
  - teal
milestone: m-18
dependencies: []
priority: low
ordinal: 1093000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
tools/apidoc/write/declarations.tl still loads tl.lua into the apidoc paw through api.runtime_file, because it uses the parser. It is a source-tree tool, not the kernel's path. Move it to a verb of paw lang, so that no paw state loads tl.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 No Lua state of paw, the apidoc run included, loads tl.lua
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

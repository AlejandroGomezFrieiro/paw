---
id: TASK-455
title: Triage the diagnostics of lua-language-server on the runtime and extensions
status: To Do
assignee: []
created_date: '2026-11-29T18:50:00Z'
updated_date: '2026-12-06T09:15:00Z'
labels:
  - agent:worker
  - lua
  - tooling
milestone: m-7
dependencies: []
priority: medium
ordinal: 719000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The lua-language-server plugin of Claude Code now shows its diagnostics to each agent after each edit. On 2026-11-29 it reported, among others: redundant-parameter (a function annotated with 1 argument called with 2) in audition.lua, flow.lua, fx.lua, help.lua and pick.lua; undefined-doc-name `contracts.ExtEntry` in ext.lua; undefined global `bit32` in portable.lua; ambiguity-1 in kit.lua. Decide for each class: a real fault to fix, a wrong annotation to fix, or a rule to turn off in .luarc.json with a reason. The goal is a runtime that gives no lua-ls diagnostics, so that a new one is a signal to the agent and not noise. tlcheck and luacheck stay the gate.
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

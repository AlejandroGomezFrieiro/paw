---
id: TASK-923
title: MODO BASS 2 shows no parameters in paw
status: To Do
assignee: []
created_date: '2026-12-18T20:48:00Z'
labels:
  - agent:builder
  - plugins
  - bug
milestone: m-25
dependencies: []
priority: high
ordinal: 1195000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Owner report 2026-12-18: paw shows no parameters at all for MODO BASS 2 (VST3 through yabridge). Find why: getParameterCount at load, a parameter list the plugin sets up later and announces with restartComponent (kReloadComponent or kParamTitlesChanged, which paw ignores today, see TASK-914), or the controller that paw talks to. Fix the cause and show the parameters.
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

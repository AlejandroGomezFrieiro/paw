---
id: TASK-954
title: >-
  Plugin loads: a helper makes only its plugin, a load stops on no progress,
  loads go in the order of need
status: In Progress
assignee: []
created_date: '2026-12-20T07:44:00Z'
updated_date: '2026-12-20T08:12:00Z'
labels:
  - agent:builder
  - plugins
  - bug
milestone: m-25
dependencies: []
priority: high
ordinal: 1226000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Build of ADRs 0231 and 0232. Design: backlog/docs/designs/load-and-save.md part 5, steps 5 to 10 (F6 PluginSource and the helper without a scan; F7 the cache lock, the temp name per pid, the scan mark with a pid; F9 LoadCause and the field cause, missing only for a plugin that is not there; F8 LoadWatch on CPU and disk progress; F11 the order of need; F12 and F10 the status line loading n/m, the end message, :plugins.restart). Also backlog/docs/designs/silent-renders.md step 10 (status failed and why in DeviceView, the problems text), which needs F9. Fixes [B4] [B5] and the 'not installed or did not load' message.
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

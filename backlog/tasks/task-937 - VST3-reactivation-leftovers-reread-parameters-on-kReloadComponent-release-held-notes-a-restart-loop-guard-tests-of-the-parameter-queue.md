---
id: TASK-937
title: >-
  VST3 reactivation leftovers: reread parameters on kReloadComponent, release
  held notes, a restart loop guard, tests of the parameter queue
status: To Do
assignee: []
created_date: '2026-12-18T22:06:00Z'
labels:
  - agent:worker
  - plugins
milestone: m-18
dependencies: []
ordinal: 1209000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Review of the plugin host bundle (soft findings): (1) kReloadComponent with a new parameter list leaves param_ids, params and midi_map as they were: read them again. (2) Held notes are not released over setActive(0/1); a note can stick in HeldNotes. (3) A plugin that asks restartComponent(kLatencyChanged) inside setActive reactivates on every idle: count reactivations per idle; set_up_again ignores 'took'. (4) No unit test of ParamQueue::add/put: the 32-point limit, same frame replaces, out of order, no free queue. (5) stub_vst3 restart and gesture tests use process-wide statics: safe under nextest only; make them per instance. (6) take_lost then let_go clears every held parameter, not only the lost one (accepted by ADR 0216).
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

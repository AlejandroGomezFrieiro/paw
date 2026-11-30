---
id: TASK-518
title: 'Types at ports: the follow-ups of TY'
status: To Do
assignee: []
created_date: '2026-11-30T21:02:00Z'
labels:
  - agent:builder
  - follow-up
milestone: m-18
dependencies: []
priority: low
ordinal: 786000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Follow-ups of TASK-317 (ADR 0098). (a) A type check of lane-to-producer wires, and of extension converters of tier bake on wires. (b) kinds_list("producer") lists mono and stereo. (c) The graph view marks a node with x before Enter when a wire has a gap of type (one check per node). (d) The default output of a part into a group with another count of channels is checked.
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

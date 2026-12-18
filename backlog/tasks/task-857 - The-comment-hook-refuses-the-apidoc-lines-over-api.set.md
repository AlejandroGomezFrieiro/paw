---
id: TASK-857
title: The comment hook refuses the apidoc lines over api.set
status: To Do
assignee: []
created_date: '2026-12-16T05:08:00Z'
labels:
  - agent:worker
milestone: m-18
dependencies: []
priority: low
ordinal: 1112000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found by the onset and tempo measurement: tools/comment-hook.py refuses the // lines that tools/apidoc.lua reads over each api.set of crates/paw-core/src/measure/mod.rs, so an agent cannot write them with the edit tools. Either let the hook allow the apidoc block over api.set( in the kernel files that tools/apidoc/read/rust.tl reads, or move the measure functions to define! like the other API files. Pick the one that keeps one way to document a kernel function.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 An edit that adds a documented api.set function passes the hook, or measure uses define!
- [ ] #2 The apidoc check gives the same api.md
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

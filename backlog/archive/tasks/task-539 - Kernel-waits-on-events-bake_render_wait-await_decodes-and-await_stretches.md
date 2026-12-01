---
id: TASK-539
title: 'Kernel waits on events: bake_render_wait, await_decodes and await_stretches'
status: To Do
assignee: []
created_date: '2026-12-01T09:28:00Z'
updated_date: '2026-12-01T19:00:00Z'
labels:
  - agent:worker
milestone: m-18
dependencies: []
priority: low
ordinal: 807000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The stepped-engine waits of TASK-381 now block on their events; three sleep loops remain: bake_render_wait, await_decodes and await_stretches. Make each wait on its event with the old limit as a loud bound, with a Rust test without sleep.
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
2026-12-01 PO: archived. On main, await_decodes and await_stretches block on the end of a decode (stretching.rs), and bake_render_wait blocks on the end of a bake (freezing.rs) after TASK-381 and TASK-551. The missing end of a dropped task is TASK-574.
<!-- SECTION:NOTES:END -->

---
id: TASK-942
title: A stopped clip job sends no event, so a waiting render can stay waiting
status: Done
assignee: []
created_date: '2026-12-19T00:05:00Z'
updated_date: '2026-12-22T10:27:00Z'
labels:
  - agent:builder
  - render
milestone: m-18
dependencies: []
ordinal: 1214000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Follow-up of the stems fix: Rendered::Nothing and Rendered::Unused in crates/paw-core/src/session/clip_jobs.rs send no event; a render that waits in paw.render's queue can wait for ever after one. A kernel event 'the render thread is free' closes it (needs an ADR).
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
Moved into TASK-973 item 4 (repeatable renders and the utau engine bundle). Take it there.

2026-12-22: done with TASK-973.
<!-- SECTION:NOTES:END -->

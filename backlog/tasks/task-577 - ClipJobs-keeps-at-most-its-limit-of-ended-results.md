---
id: TASK-577
title: ClipJobs keeps at most its limit of ended results
status: To Do
assignee: []
created_date: '2026-12-01T19:35:00Z'
labels:
  - agent:worker
  - tests
milestone: m-18
dependencies: []
priority: low
ordinal: 845000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Follow-up of TASK-554 review: no test covers ENDED_KEPT (64). A unit test in session/clip_jobs/jobs.rs: 65 ended results drop the oldest, and a glued oldest gives its file as unused.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The test fails when the limit check changes from > to >=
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

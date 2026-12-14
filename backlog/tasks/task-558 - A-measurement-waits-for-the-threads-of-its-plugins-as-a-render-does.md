---
id: TASK-558
title: A measurement waits for the threads of its plugins as a render does
status: Done
assignee: []
created_date: '2026-12-01T16:02:00Z'
updated_date: '2026-12-14T05:35:00Z'
labels:
  - agent:builder
milestone: m-25
dependencies: []
priority: low
ordinal: 826000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
offline.rs: a measurement plays the silent blocks only and does not wait for the threads of its plugins (48 ms of sleep was too short for a model). Ask the main thread as a render does (ADR 0111, session/render/job.rs).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A measurement with a slow plugin gives the same result as a render of the same span
- [ ] #2 No sleep; tests use the manual clock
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

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-01 PO: TASK-541 is the same fault and is archived as a duplicate.

12-13 owner: moved into m-25 by the stability audit.

12-14: merged (review MERGE + round: README, 4 tests, ADR priority line; merge check all passed). ADR 0171 accepted; 06/08/09 updated.
<!-- SECTION:NOTES:END -->

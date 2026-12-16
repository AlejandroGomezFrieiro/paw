---
id: TASK-859
title: 'Document: accessors in place of pub fields'
status: To Do
assignee: []
created_date: '2026-12-16T09:05:00Z'
labels:
  - agent:worker
  - refactor
milestone: m-18
dependencies: []
priority: low
ordinal: 1115000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The crate paw-model made the fields of Document (undo, revisions, next_id and others) pub, because paw-core reads them. Give Document accessors and make the fields private again, so the session cannot change the document past its edits. Size S to M. No change of behavior.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The fields of Document are private; paw-core uses accessors
- [ ] #2 nextest of paw-model and paw-core passes with no test changed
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

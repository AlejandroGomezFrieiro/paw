---
id: TASK-1006
title: A frozen group or subproject with no sound is named in an export
status: To Do
assignee: []
created_date: '2026-12-22T10:47:00Z'
labels:
  - agent:builder
milestone: m-18
dependencies: []
priority: medium
ordinal: 1278000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Left from the review of TASK-991 (2026-12-22). crates/paw-core/src/sync/clips.rs, frozen_notes: a frozen group and a frozen block of a subproject have no notes of their own, so a silent one gets no line. Live, the silent child is named. Judge them by the notes of the held children. Proof: a group whose only child has a bypassed synth, then :freeze of the group and an export.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A frozen group and a frozen subproject with no sound are named, and one that sounds is not
- [ ] #2 docs/reference/export.md and ADR 0268 say so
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

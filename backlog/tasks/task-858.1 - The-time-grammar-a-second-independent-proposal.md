---
id: TASK-858.1
title: 'The time grammar: a second, independent proposal'
status: Done
assignee: []
created_date: '2026-12-16T07:56:00Z'
updated_date: '2026-12-16T13:10:00Z'
labels:
  - agent:builder
  - ux
  - design
milestone: m-27
dependencies: []
parent_task_id: TASK-858
priority: high
ordinal: 1114000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Owner 2026-12-16: a second proposal for the time grammar, from another model (Fable), made without reading the first. The orchestrator compares both, then asks the owner. Same questions and deliverables as TASK-858.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A design doc with one recommended grammar, made without reading the TASK-858 branch or report
- [ ] #2 A proposed ADR in pending-arch
- [ ] #3 A spec for a browser prototype under that grammar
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
Report in: design doc-1 and prototype spec doc-2 on branch task-858.1-time-grammar-second; proposed ADR 0189. Waits for 858 to compare.

Merged prototype published (artifact 6e2df4fe-2026-4b78-9d57-0f0d8e581a3d): spec A as base, 9 switches for the A/B differences, 17 tasks. Analysis: loop 1 phrase, line 1, take 3 2; slide never found; vibrato gives no false slices. Waits for the owner's answers.

Proposal A kept as doc-4 and doc-5, superseded by ADR 0188. ADR 0189 rejected.

Merged (2fb3078) after TASK-868 fixed the flaky media test.
<!-- SECTION:NOTES:END -->

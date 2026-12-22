---
id: TASK-849
title: Edits paint only the rows that the model change touched
status: To Do
assignee: []
created_date: '2026-12-16T00:24:00Z'
updated_date: '2026-12-22T07:25:00Z'
labels:
  - agent:builder
  - performance
milestone: m-18
dependencies:
  - TASK-847
priority: medium
ordinal: 1104000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Paste costs 72 M instructions (p95 17 to 110 ms under load) and undo 54 M (p95 10 to 64 ms). The goal of 50 ms from key to output for edits needs a design: after a model change, the kernel paints only the rows of the parts that changed. Propose an ADR first.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Paste and undo on the large song reach p95 under 50 ms from key to terminal output, 3 runs, with the spread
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
2026-12-22: after the first release. The reviews point to faults and not to speed.
<!-- SECTION:NOTES:END -->

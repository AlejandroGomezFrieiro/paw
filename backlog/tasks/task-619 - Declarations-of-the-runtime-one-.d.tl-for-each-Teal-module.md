---
id: TASK-619
title: 'Declarations of the runtime: one .d.tl for each Teal module'
status: In Progress
assignee: []
created_date: '2026-12-02T19:09:00Z'
updated_date: '2026-12-06T07:27:00Z'
labels:
  - agent:worker
milestone: m-24
dependencies: []
priority: high
ordinal: 887000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
ADR 0125 (TASK-615). tools/apidoc.lua writes a .d.tl for each module of the runtime, and paw.d.tl requires the declarations, not the sources. Today one check reads 147 000 lines of source (14 to 24 G instructions, about 1 GB of garbage); with declarations about 171 M. Absorbs part of TASK-613.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 apidoc check covers the declarations
- [ ] #2 One paw.lang.check of a small extension runs under 0.5 G instructions (bench, counts)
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
12-02: agent stopped by the owner's request (only TASK-617 runs). Uncommitted partial work stays in its worktree; the next agent reads it or starts fresh.
<!-- SECTION:NOTES:END -->

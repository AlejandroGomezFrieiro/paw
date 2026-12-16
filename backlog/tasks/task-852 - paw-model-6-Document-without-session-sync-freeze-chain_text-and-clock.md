---
id: TASK-852
title: 'paw-model 6: Document without session, sync, freeze, chain_text and clock'
status: In Progress
assignee: []
created_date: '2026-12-16T02:13:00Z'
updated_date: '2026-12-16T05:13:00Z'
labels:
  - agent:builder
  - refactor
milestone: m-22
dependencies:
  - TASK-851
priority: high
ordinal: 1107000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Document has 11 279 lines and 122 model references, and reaches 8 higher modules. Cut its edges to session, sync, freeze, chain_text and clock. Size L: split again at the start.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Document names no session, sync, freeze, chain_text or clock, and the suite passes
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

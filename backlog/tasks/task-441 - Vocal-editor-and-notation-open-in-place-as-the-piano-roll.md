---
id: TASK-441
title: Vocal editor and notation open in place, as the piano roll
status: In Progress
assignee: []
created_date: '2026-11-29T15:41:00Z'
updated_date: '2026-11-29T23:20:00Z'
labels:
  - agent:worker
  - ux
milestone: m-15
dependencies:
  - TASK-422
priority: medium
ordinal: 600000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Follow-up of TASK-422: the piano roll opens in place through paw.ui.edit (ADR 0062). The vocal editor of utau and the notation view still open a split. Move them to paw.ui.edit so that every editor of a clip opens the same way, and roll_open=split keeps the split.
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
2026-11-30: a worker builds it on branch task-441-editors-open-in-place. Criteria given in the brief: the vocal editor and the notation view open in place by default and in a split with the option, real-key tests, docs updated.
<!-- SECTION:NOTES:END -->

---
id: TASK-602
title: Chord reading refuses a step that is not finite or under 1/64 beat
status: In Progress
assignee: []
created_date: '2026-12-02T10:05:00Z'
updated_date: '2026-12-02T10:06:00Z'
labels:
  - agent:worker
milestone: m-24
dependencies: []
priority: high
ordinal: 870000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
paw.api.harmony_notes(-1) grew one Vec to 5 GB on main (19 GB on a branch, an OOM kill on 12-02). The fix exists as commit 442222d on the branch of TASK-587.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Each harmony function that takes a step refuses a bad step with an error that names it; a reading reads a bounded number of windows; tests/api_boundary.lua passes under the memory cap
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

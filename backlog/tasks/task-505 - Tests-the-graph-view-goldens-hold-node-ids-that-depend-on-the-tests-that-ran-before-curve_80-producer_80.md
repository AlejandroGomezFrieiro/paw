---
id: TASK-505
title: >-
  Tests: the graph view goldens hold node ids that depend on the tests that ran
  before (curve_80, producer_80)
status: Done
assignee: []
created_date: '2026-11-30T18:35:00Z'
updated_date: '2026-11-30T18:57:00Z'
labels:
  - agent:worker
  - bug
  - tests
milestone: m-16
dependencies: []
priority: high
ordinal: 773000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found by TASK-502: under tests/tools/suite.sh only graph (or only lane), tests/graph_view.lua curve_80 and producer_80 fail on node ids (strip #46 against #137); the whole file passes. A golden must not depend on test order: start each test from T.fresh, or print ids relative to the part, or mask them in the golden. Fix the test, not the view, unless the view shows raw ids to the user (then decide which).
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
2026-11-30: worker started.

On main in merge e8605a78803a (2026-11-30), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

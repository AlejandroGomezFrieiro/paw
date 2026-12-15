---
id: TASK-844
title: Highlights::get hashes each group name with SipHash on each call
status: To Do
assignee: []
created_date: '2026-12-15T22:21:00Z'
labels:
  - agent:worker
  - performance
milestone: m-18
dependencies: []
priority: low
ordinal: 1099000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found by the piano roll open work: Highlights::get in crates/paw-core/src/grid.rs hashes the group name with SipHash on each call, about 2 M instructions on a full-window draw. A faster hash or an index of each group would cut it. Profile first.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A full-window draw of the large song spends at least 1.5 M fewer instructions in Highlights::get, 3 runs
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

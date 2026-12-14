---
id: TASK-557
title: 'extensions/drums: the reload test passes alone'
status: Done
assignee: []
created_date: '2026-12-01T16:02:00Z'
updated_date: '2026-12-14T18:24:00Z'
labels:
  - agent:worker
  - tests
milestone: m-24
dependencies: []
priority: low
ordinal: 825000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The test 'the keys of a set stay after the extension unloads and loads again' fails under suite.sh only load: paw.ext.loaded.drums is nil when the tests before it do not run. The test must load drums itself (found by TASK-381).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 suite.sh only load passes; the test makes the state it reads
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
2026-12-01 PO: TASK-540 is the same test and is archived as a duplicate.

12-06 triage: moved to m-24 (no flaky or order-dependent tests before the release).

12-14: already fixed on main. The test calls load() first and passes alone; the drums part passes in a shuffled order (--shuffle 7). Every drums test makes its own state. No change.
<!-- SECTION:NOTES:END -->

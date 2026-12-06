---
id: TASK-665
title: >-
  Tests run the same on CI as locally: core pin, sealed environment, no
  wall-clock limits, CI workflows, and a cheaper Lua harness
status: Done
assignee: []
created_date: '2026-12-06T15:04:00Z'
updated_date: '2026-12-06T18:51:00Z'
labels:
  - agent:builder
milestone: m-24
dependencies: []
priority: high
ordinal: 933000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Phase 0 and 1 of the test plan of 2026-12-06. Brief: .orchestrator/briefs/TESTCUT-A.md
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The suite on 4 cores, shuffled, in the sealed env passes; CI runs that shape; suite.out gives the ms of each test; small parts share a paw
- [ ] #2 Each removed or merged test is listed in the report with the test that now guards its rule; no rule is left unguarded unless the report names it
- [ ] #3 merge-check passes; the CI shape (shuffled, 4 cores) passes for the changed parts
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
On main in merge 3b26bf466c789 (2026-12-06), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

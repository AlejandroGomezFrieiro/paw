---
id: TASK-673
title: >-
  Test guidance: the lessons of the test rework in the skills, the coding
  standards and the docs
status: Done
assignee: []
created_date: '2026-12-06T17:08:00Z'
updated_date: '2026-12-06T19:36:00Z'
labels:
  - agent:worker
milestone: m-24
dependencies:
  - TASK-665
priority: high
ordinal: 941000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Put the eleven rules of the test rework of 2026-12-06 (one rule at one level; families as data tables, properties or model tests; never old tests in sequence in one test; no wall clock; nothing of the machine; order-free; cheap setup; a mutation shows a test can fail; tiers window/release/hardware; measure by lines and time; the merge gate runs the CI shape) into the places every contributor and agent reads: .claude/skills/lua-testing, rust-testing, prune-tests, paw-code (the test part and part 7), CODING_STANDARDS.md (the test section) and docs/how-to/run-the-tests.md (contributors). The orchestrator's source text: the brief TEST-LESSONS in the local orchestration folder (the orchestrator pastes it into the brief). Keep each skill's own voice; no copy of the same text in four places: one home per rule, links from the others.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Each rule has one home in a skill or CODING_STANDARDS, and the other places link to it
- [ ] #2 The lua-testing and rust-testing skills show a table test, a property test and the event wait as examples from the code (file:line)
- [ ] #3 Vale 0 alerts on the changed pages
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
On main in merge 0aa65b6d687b9 (2026-12-06), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

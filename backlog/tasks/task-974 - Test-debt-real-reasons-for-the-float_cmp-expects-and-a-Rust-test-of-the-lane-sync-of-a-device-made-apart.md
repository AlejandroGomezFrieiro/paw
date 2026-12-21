---
id: TASK-974
title: >-
  Test debt: real reasons for the float_cmp expects, and a Rust test of the lane
  sync of a device made apart
status: Done
assignee: []
created_date: '2026-12-21T03:27:00Z'
updated_date: '2026-12-21T17:26:00Z'
labels:
  - agent:worker
  - tests
milestone: m-24
dependencies: []
priority: medium
ordinal: 1246000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
What TASK-971 left. Area: Rust test code in paw-core, paw-engine, paw-model, paw-plugins and paw-tui.
1. About 40 places carry #[expect(clippy::float_cmp, reason = "debt: pay down")] (find them with git grep float_cmp). For each, one of: compare with a tolerance that fits the value (an epsilon, or a helper of the test crate); keep the exact compare with a true reason (for example: a whole number of milliseconds is exact in a float); or compare integers. No reason says 'debt'.
2. The sync fix of the automation lanes of a device that is made apart (crates/paw-core/src/sync/mapper.rs and parts.rs) has a Lua test only. Add a Rust test in sync/tests.rs with a factory that has starts_apart.
Do not turn a test into a weaker one: a tolerance must still fail when the value is wrong.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 git grep float_cmp in *.rs finds no reason with the word debt
- [ ] #2 Each changed compare still fails on a wrong value (one mutation per file shows it)
- [ ] #3 A Rust test in sync/tests.rs fails when the lane rebuild of a device made apart is removed
- [ ] #4 cargo clippy --all-targets -D warnings has 0 warnings on the crates that changed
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
On main in merge 102106479b845b (2026-12-21), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

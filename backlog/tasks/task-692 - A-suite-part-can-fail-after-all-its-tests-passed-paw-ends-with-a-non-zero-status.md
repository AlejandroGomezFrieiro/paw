---
id: TASK-692
title: >-
  A suite part can fail after all its tests passed: paw ends with a non-zero
  status
status: Done
assignee: []
created_date: '2026-12-07T05:47:00Z'
updated_date: '2026-12-07T08:06:00Z'
labels:
  - agent:builder
milestone: m-24
dependencies: []
priority: high
ordinal: 960000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Seen 12-07 in the merge checks of a batch (changed parts, shuffled, load high): tests/bakes.lua printed 'all passed' and 'leaves no state behind', and the harness failed the part because the paw process ended with a non-zero status. No panic or message in the output. It did not come again in 20 runs alone, and the full suite of the same tree passed. A crash or an error at the exit of paw (a bake thread, the engine, the watchdog, a signal of the new limit) is a real fault. Find the status and the cause.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The harness prints the exit status or signal of a paw that ends badly after its tests passed (a test of the harness)
- [ ] #2 The cause is found and fixed, with a test that fails without the fix; or the status is recorded with a core dump path for the next time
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
On main in merge 708744ffc89e0 (2026-12-07), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

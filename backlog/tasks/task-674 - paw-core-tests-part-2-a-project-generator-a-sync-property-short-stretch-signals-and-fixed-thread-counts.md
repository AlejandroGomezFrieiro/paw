---
id: TASK-674
title: >-
  paw-core tests part 2: a project generator, a sync property, short stretch
  signals and fixed thread counts
status: Done
assignee: []
created_date: '2026-12-06T17:08:00Z'
updated_date: '2026-12-22T07:25:00Z'
labels:
  - agent:builder
  - needs-owner
milestone: m-24
dependencies:
  - TASK-666
priority: medium
ordinal: 942000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Follow-up of TASK-666. R1: arb_project() for the folder round trip, which replaces the families in nests.rs, chain_file/tests.rs, lanes.rs, lane_strips.rs. R3: edits synced one by one compile the events of the project sent whole, which replaces families in sync/tests.rs. Shorter stretch signals with a stated tolerance per rule. Session tests set their bake slots and engine threads, not from the core count. Ring a bell on bake progress so the progress wiring gets an end-to-end test. Rules: TEST-LESSONS (measure by lines and time).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Lines of paw-core test code fall by at least 15 % with no rule left unguarded
- [x] #2 No paw-core test depends on the core count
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
12-15 merged after a review round. AC2 met: Threads through KernelOpts and Session::new, tests give fixed counts, FILE_THREADS 8, Scheduler has no Default (fixed a decode-bake regression of round 1). New: sync property, folder round-trip property, nest folder layout property, a piece-edit cost test, a bake progress ring test. AC1 NOT met: test lines -0.2 % (30186 to 30124); the builder found only about 200 honest lines more. Owner question: accept the shortfall, or judge this work by time and rules covered. ADR 0175 accepted. The 2 rows for the rust-testing skill property table are for the owner (skills are write-denied to agents).

2026-12-22: closed with criterion 1 NOT met: test lines fell by 0.2 %, not 15 %. The work is merged, and no further cut without a loss of a guarded rule was found.
<!-- SECTION:NOTES:END -->

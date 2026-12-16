---
id: TASK-870
title: 'Test: the Rust page-release test of paw-engine samples reads resident memory'
status: Done
assignee: []
created_date: '2026-12-16T17:56:00Z'
updated_date: '2026-12-16T23:40:00Z'
labels:
  - agent:worker
  - tests
  - flake
milestone: m-24
dependencies: []
priority: high
ordinal: 1138000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
crates/paw-engine/src/samples.rs test a_release_gives_back_the_pages_of_sound_on_the_disk_that_were_read failed once in a full paw-engine run under load on 2026-12-16 and passed alone. It keeps a lower bound on resident pages, which the kernel can evict between two reads (the cause that the Lua test of the same store had). Make it read the store's own count of releases (the counter that the Lua test uses through api.media_releases), not resident memory.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The test reads the store's release count, not resident memory; a mutation that skips the release fails it
- [x] #2 No test of paw-engine reads resident memory as a lower bound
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
Reviewed: the test reads releases() (0 to 1) and the same sample sum, not resident memory; the release mutation fails it. The lower bound in devices/dsp.rs is removed too; its upper bound stays. Flake check and merge queued.

Merged. Flake check passed.
<!-- SECTION:NOTES:END -->

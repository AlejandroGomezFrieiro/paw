---
id: TASK-716
title: An edit of every note does not diff the notes of each clip
status: To Do
assignee: []
created_date: '2026-12-08T11:07:00Z'
labels:
  - agent:worker
milestone: m-18
dependencies: []
ordinal: 984000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the cheaper whole-song chord reading. On :%quantize and u of the large bench project, Harmony::update spends 7.4 M in Changes::replace and 5.0 M in the sort of the sounding notes of each clip, then reads the whole song and uses neither. Skip the per-clip diff when the update reads the song whole.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 api:harmony_revision of :%quantize 1/4 and u under 35 M on the large bench project (layers bench)
- [ ] #2 The harmony tests pass unchanged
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

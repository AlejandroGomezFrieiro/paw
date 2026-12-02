---
id: TASK-609
title: tests/guides_howto.lua grows to the memory cap in some test orders
status: Done
assignee: []
created_date: '2026-12-02T13:44:00Z'
updated_date: '2026-12-02T17:15:00Z'
labels:
  - agent:builder
milestone: m-24
dependencies: []
priority: high
ordinal: 877000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Release gate run 2 (12-02), suite --shuffle 202: guides_howto.lua peaked at 3903 MB and failed at the 4 GB cap (memory allocation of 1032 bytes failed). In every other run it peaks at 2.0 to 2.2 GB. Something keeps memory that only builds up in some orders: a leak or a cache without a bound.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The cause is found and named (what keeps the memory, and which tests make it grow)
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
12-02: superseded by TASK-615 (ADR 0123: the collector always runs; the collector job is removed). Branch task-609-howto-memory is not merged. Cause for AC #1: the stopped collector plus the Teal compiles of a cold cache.
<!-- SECTION:NOTES:END -->

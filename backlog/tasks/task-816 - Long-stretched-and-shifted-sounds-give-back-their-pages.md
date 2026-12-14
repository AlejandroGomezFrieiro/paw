---
id: TASK-816
title: Long stretched and shifted sounds give back their pages
status: To Do
assignee: []
created_date: '2026-12-14T20:09:00Z'
labels:
  - agent:builder
  - performance
  - engine
  - memory
milestone: m-18
dependencies: []
priority: low
ordinal: 1071000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Follow-up of the render memory work (12-14). Pages of the sounds of long stretched or pitch-shifted clips are not given back. A finished stretch on disk is read-only and can be released like a decoded file; a growing anonymous sink must never get MADV_DONTNEED, because that zeroes its sound.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A render of a long stretched clip returns resident memory near idle; a test shows a growing sink keeps its sound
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

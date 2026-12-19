---
id: TASK-945
title: Check the Spanish per-note phonemizer against the real utau engine
status: To Do
assignee: []
created_date: '2026-12-19T07:36:00Z'
labels:
  - agent:worker
  - utau
milestone: m-18
dependencies: []
ordinal: 1217000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Follow-up of the utau fix for large songs: the fixes for the stale phoneme row and the missing Problems entries rest on an analysis of lost engine messages, not on a run with OpenUtau. Run the Spanish case (po=Spanish on English-phonemizer notes) with a built engine and a voicebank with dsdict-es, in scratch XDG folders.
<!-- SECTION:DESCRIPTION:END -->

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

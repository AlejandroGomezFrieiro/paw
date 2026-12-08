---
id: TASK-717
title: path_of and key_path of a long song after an edit
status: To Do
assignee: []
created_date: '2026-12-08T11:07:00Z'
labels:
  - agent:builder
milestone: m-18
dependencies: []
ordinal: 985000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the cheaper whole-song chord reading. Each edit runs path_of over every window, about 6 k instructions a window (1.5 M for 248 windows on the large bench project), so the cost grows with the length of the song. Design first: an incremental Viterbi from the first changed window.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 An edit of one window of a long song runs path_of from that window only, with the same reading (parity test)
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

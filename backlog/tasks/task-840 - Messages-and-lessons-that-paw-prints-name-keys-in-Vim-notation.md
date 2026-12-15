---
id: TASK-840
title: Messages and lessons that paw prints name keys in Vim notation
status: To Do
assignee: []
created_date: '2026-12-15T19:22:00Z'
labels:
  - agent:worker
  - ui
milestone: m-18
dependencies: []
priority: low
ordinal: 1095000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The screen writes keys in Vim notation (ADR 0178), but text that paw prints itself still uses the old names: the notation message 'Enter E and step on', the tutor lessons, and others. Find each message, hint and lesson text that names a key, and write it through hint_key or in Vim notation. The course in docs/tutorials/course is generated from the lessons.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A search of runtime/, extensions/ and the lessons finds no key named as Enter, Space, Esc or Ctrl- in text that paw shows
- [ ] #2 Tests that read the changed messages pass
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

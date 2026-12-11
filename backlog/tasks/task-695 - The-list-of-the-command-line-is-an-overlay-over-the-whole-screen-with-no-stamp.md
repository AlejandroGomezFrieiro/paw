---
id: TASK-695
title: The list of the command line is an overlay over the whole screen with no stamp
status: To Do
assignee: []
created_date: '2026-12-07T05:57:00Z'
updated_date: '2026-12-11T21:29:00Z'
labels:
  - agent:worker
  - terminal-first
milestone: m-25
dependencies: []
priority: medium
ordinal: 700
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the overlay layer merge: views/cmdline.lua places its box inside its draw, so its overlay covers the whole screen with no stamp. Give the exact box (it may wait for the command line in Rust).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Compare displayed cells and press hits after typing, shrinking the list, resizing and Esc. Count unchanged background rows. No stale overlay or redraw of the whole view for a local change.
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

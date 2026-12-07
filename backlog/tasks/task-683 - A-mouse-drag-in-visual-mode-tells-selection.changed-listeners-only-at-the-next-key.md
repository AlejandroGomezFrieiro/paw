---
id: TASK-683
title: >-
  A mouse drag in visual mode tells selection.changed listeners only at the next
  key
status: To Do
assignee: []
created_date: '2026-12-07T02:02:00Z'
labels: []
milestone: m-18
dependencies: []
ordinal: 951000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the merge of the Rust selection: the keymap calls selection.follow after keys, so a drag in visual mode reaches selection.changed listeners only at the next key.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A drag in visual mode sends selection.changed in the same turn (a test with a mouse drag through T.input)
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

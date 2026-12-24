---
id: TASK-1032
title: A launcher recording tells which notes its slot does not keep
status: To Do
assignee: []
created_date: '2026-12-24T11:44:00Z'
updated_date: '2026-12-24T11:48:00Z'
labels:
  - agent:worker
milestone: m-18
dependencies: []
priority: medium
ordinal: 1304000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Notes of a take outside the bars of the slot go away with the take when the slot has at least one note, with no message (main too, read by a builder 2026-12-24). A latch or write pass of automation that goes on into the next block of a subproject also writes nothing there and says nothing. The sound clip under a slot, which this ticket first told of, is not on main and is fixed in the work on recording in a subproject.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A note that the slot does not keep is told in the message
- [ ] #2 One u takes the recording back
- [ ] #3 A pass that goes on into another block tells it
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

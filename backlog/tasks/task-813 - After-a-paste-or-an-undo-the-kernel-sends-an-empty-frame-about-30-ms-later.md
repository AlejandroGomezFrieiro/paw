---
id: TASK-813
title: After a paste or an undo the kernel sends an empty frame about 30 ms later
status: In Progress
assignee: []
created_date: '2026-12-14T18:01:00Z'
updated_date: '2026-12-14T22:56:00Z'
labels:
  - agent:worker
  - performance
  - terminal-first
milestone: m-25
dependencies: []
priority: low
ordinal: 1068000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found 12-14 by the key response bench (bench/response.md): on the small song, each paste and undo is followed about 30 ms later by an empty frame of 10 bytes. It is a wasted wake and write for each edit. Find what asks for the second frame (a timer, a derived job or a status refresh) and merge it into the frame of the edit, or send nothing when nothing changed.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A paste and an undo each send one frame, shown by the bench's frame count or a test of the frames sent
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

---
id: TASK-697
title: A live test of attr reads the playhead by polling and fails under load
status: Done
assignee: []
created_date: '2026-12-07T07:48:00Z'
updated_date: '2026-12-08T06:46:00Z'
labels:
  - agent:worker
milestone: m-24
dependencies: []
priority: high
ordinal: 965000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Seen 12-07 in a full suite under load (in a branch that does not touch audio): tests/attr.lua 'a delayed note plays as early live as it renders' failed; it passed alone and in repeat 10. The test polls T.level and paw.transport.position in T.until_ and wants the onset in [1.75, 1.97): under load a poll comes late, so the read position is past the window. That is a wait on the wall clock (TEST-LESSONS rule 4). Quarantined the same day.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The onset is read from the engine (a meter event or a block clock with the position of the first block over the level), not from a poll
- [ ] #2 The test passes 50 runs shuffled on 4 cores under load; the quarantine line is removed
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
On main in merge e4dfebb719ac0 (2026-12-08), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

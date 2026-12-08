---
id: TASK-721
title: A watch cache keeps the option names it heard after its readers go
status: Done
assignee: []
created_date: '2026-12-08T17:47:00Z'
updated_date: '2026-12-08T23:12:00Z'
labels:
  - agent:worker
milestone: m-23
dependencies: []
ordinal: 989000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From TASK-663. paw.events.hear (options.tl Watch:finish, derived.tl ctx:option) never drops a name. After one frontend.watch and unwatch, the zoom option stays heard, so each zi and zo runs the Lua part of the end of the turn. Fix: an unhear, counted as count_name counts, so that a name goes when its last reader goes.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 zi and zo after a watch and an unwatch give 0 close_turn (kernel call count, real keys)
- [ ] #2 A name that a second reader still hears stays heard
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
On main in merge c7f5306e2b1541 (2026-12-09), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

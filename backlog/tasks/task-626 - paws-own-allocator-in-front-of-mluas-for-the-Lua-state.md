---
id: TASK-626
title: paw's own allocator in front of mlua's for the Lua state
status: Done
assignee: []
created_date: '2026-12-02T19:09:00Z'
updated_date: '2026-12-07T11:11:00Z'
labels:
  - agent:builder
milestone: m-24
dependencies:
  - TASK-620
priority: high
ordinal: 894000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
ADR 0123 point 4 (TASK-615). Counts in atomics (in use, all allocated), the faster pace over the soft size, mi_collect after the idle job collector; begin/finish of paw.collector go (benches count all bytes). Never returns NULL (mlua keeps unlikely_memory_error true).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A count of allocated bytes for a known script matches
- [ ] #2 bench/profile/gc.lua whole run within 2 percent of main
- [ ] #3 No paw.api call gets slower (mlua's protected path stays off)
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
12-07: built (7054bdd, 6a01e70); report in; under review. gc.lua whole +0.9 % (inside spread), api calls unchanged.

12-07 review: merge verdict; short round (free_pages hook test, mi_collect slice cost, doc wording).

12-07: review round done (88d9f17): free_pages kernel test; mi_collect slice 34-52 ms once after a heap over 512 MB, accepted (one block, under the key budget). Ready to merge.

On main in merge d5e64d379f00c (2026-12-07), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

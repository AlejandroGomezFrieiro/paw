---
id: TASK-884
title: >-
  After the Teal ports: stale file names in comments, typed paw.json and
  paw.toml, and a named Result cast
status: To Do
assignee: []
created_date: '2026-12-18T05:36:00Z'
updated_date: '2026-12-18T06:13:00Z'
labels:
  - agent:worker
  - untangle
milestone: m-18
dependencies: []
priority: low
ordinal: 1156000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the review of the last Teal ports (12-18). (1) Comments that name the old .lua files and that the comment hook kept: views/inspector.tl:11, tests/files.lua:1, tests/textbuf.lua:2, the cmdwin headers (cmdline.lua), objects.tl:1581, init.tl:465 (health.lua), defaults/clips.tl:1-2, crates/paw-core/src/api/system.rs:19; delete or fix them in one pass (the comment rule allows doc comments only). (2) init.tl: print uses ...: any, use Value...; paw.json, paw.toml as small typed records, so any-allowed loses 2 entries. (3) defaults/clips.tl:47-68: as Result casts of a clip or a part; give Result a union member or a named helper. (4) defaults/parts.tl on_lane reads paw.lane_arm.* at load time, the old code at call time; restore the late lookup or say why not. (5) apidoc does not emit methods that a module adds to a record after its declaration (view:center, view:place of views/arrange).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Each item is done or the notes give the reason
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
Also (from the U10 final report): remove paw.Untyped and untyped.lua: type paw.json and paw.toml (encode/decode of paw.api), a typed record for paw.state (state_get/state_set), write/paw_d.tl errors where it now falls back to Untyped, delete write/untyped_d.tl and the Untyped header of write/partial_d.tl, update anys.tl, delete untyped.lua and untyped.d.tl, drop 'paw.Untyped 6' from any-allowed.txt, update about-teal.md. About half a day.
<!-- SECTION:NOTES:END -->

---
id: TASK-724
title: Two closures on hot paths stop LuaJIT traces
status: Done
assignee: []
created_date: '2026-12-08T18:34:00Z'
updated_date: '2026-12-08T21:59:00Z'
labels:
  - agent:worker
milestone: m-23
dependencies: []
ordinal: 992000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the JIT audit, held back because TASK-663 changed the same files. (1) runtime/lua/paw/remote.tl: before M.turn, add a module function push_pending (pending = nil, then push_all()), and write pending = paw.defer(push_pending, wait). This removes 29 'NYI: bytecode UCLO' trace stops. (2) runtime/lua/paw/keymap.tl M.expand: module functions localleader_key() and leader_name(), then return (lhs:gsub('<[Ll]ocal[Ll]eader>', localleader_key):gsub('<[Ll]eader>', leader_name)). This removes 17 'NYI: bytecode FNEW' stops. Measure with drive.py hot (aborts field).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 drive.py hot shows no UCLO stop in remote.tl and no FNEW stop in keymap.tl expand
- [ ] #2 The behavior stays the same (the full suite passes)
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
On main in merge 77085d5e34c79e (2026-12-08), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

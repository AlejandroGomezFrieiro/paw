---
id: TASK-753
title: e and ^ of the graph view run in the kernel with the follow rule
status: Done
assignee: []
created_date: '2026-12-09T22:37:00Z'
updated_date: '2026-12-10T01:44:00Z'
labels:
  - agent:worker
  - m-23
milestone: m-23
dependencies: []
ordinal: 1021000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From TASK-746: graph_keys.tl 'along' is a Lua copy of the follow rule for e and ^. A port to box.follow and box.back changed a result: e from Bass went to Reverb (the kernel took the send) where Lua stops before the master. Give box.follow a stop kind (not the master) and a tie rule by row, then port e and ^ in one change, so that the rule is in one place. Guard: the test 'e and ^ walk the whole path along the signal, across a send, and stop before the master' in tests/graph_view.lua. Also: draw_whole in api/surface.rs drops the error of made_for (let _): log it.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 e and ^ in the graph view: 0 key and 0 render, the same nodes as the Lua walk (the guard test passes)
- [x] #2 graph_keys.tl has no walk of its own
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
box.path_end/path_start take before= (a walk ends before a kind) and a label takes the row of its bus; graph_keys.tl along is gone. Guard test unchanged and green; kernel_calls e/^ 0 key 0 render; 5 mutations fail. draw_whole notifies the make error. paw-scene changed (Only.before). Reviewed by the orchestrator.

On main in merge 55e19a73332b26 (2026-12-10), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

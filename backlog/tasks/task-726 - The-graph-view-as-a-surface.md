---
id: TASK-726
title: The graph view as a surface
status: Done
assignee: []
created_date: '2026-12-08T21:03:00Z'
updated_date: '2026-12-09T21:49:00Z'
labels:
  - agent:builder
milestone: m-23
dependencies:
  - TASK-649
ordinal: 994000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
D6c, step 7 of the design of D6 (ADR 0154, decision 10), with the contract changes of ADR 0156 (highlight groups in nodes, the beam, sets of kinds, focus). It does the graph half of D9. The maker comes from the drawing code of the graph. The cards and wires are boxes in column order, the signal is links with kinds, echoes mark the text pane, and the value of the node is the info of its box (the second row). The parts of the drawing that read the cursor go. graph_keys.tl maps j k h l w b 0 $ gg G to box actions (ADR 0156 gives the kinds); e and ^ stay Lua actions with )w and (w. Each click of the graph moves to on_box.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 T.input('jkhlwbGgg') in the graph gives 0 key and 0 render (tests/kernel_calls.lua)
- [ ] #2 A click on a card or a wire label gives 1 call, with a test for each click of today
- [ ] #3 tests/graph_view.lua and tests/device_graph_keys.lua stay the same; the golden screens give the same cells, or they are made again and the report shows the old and new screens
- [ ] #4 The Lua render of the graph is not called
- [ ] #5 A change of a highlight between two frames gives the cells of a fresh frame (a Rust test that fails when the cache key leaves out the highlight revision)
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
12-09 plan: the contract of 0154 lacked highlight groups in nodes, a beam for box.down/up, a set of kinds and a first cursor. ADR 0156 accepted 12-09 (the value of the node moves from the title bar to the second row). One ticket builds 0156 and the graph.

On main in merge feb4b2c784e1a2 (2026-12-09), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

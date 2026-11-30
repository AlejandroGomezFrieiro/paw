---
id: TASK-318
title: >-
  The graph view of a part and of the project; the mixer as a filter of the
  graph; export of a part graph (GV)
status: Done
assignee: []
created_date: '2026-11-23T16:02:00Z'
updated_date: '2026-11-30T17:55:00Z'
labels:
  - agent:builder
milestone: m-16
dependencies:
  - TASK-312.6
references:
  - architecture/decisions/0024-one-project-graph.md
  - architecture/decisions/0027-mix-as-graph-nodes.md
  - architecture/decisions/0003-one-view-two-frontends.md
priority: medium
ordinal: 576000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Bundle GV of backlog/docs/designs/architecture-plan.md V2.7 step 10 (phase 5). A view of the part graph and of the project graph, in one Lua view for both frontends (ADR 0003). The mixer view becomes the graph filtered to strips, buses, sends and master, drawn as columns (ADR 0027). paw.graph.of(owner) and paw.graph.project(): connect, disconnect, export, import. Design with golden screens first (owner: UX first).

This ticket has a title and a description only. The product owner adds the acceptance criteria when its phase starts, from backlog/docs/designs/architecture-plan.md and the ADRs in the references. One Opus agent does the bundle.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Design first, in the report: golden screens (before and after) of the graph view of a part and of the project at 80 by 24 and 120 by 40, and a proposed ADR if a contract changes. The owner sees the screens before the code is blessed
- [ ] #2 One Lua view draws the graph of a part (nodes, lanes, wires, ports) and one draws the project graph (parts, buses, sends, master). The terminal and the window get the same scene (ADR 0003). Evidence: golden screens in tests, and a test that the view reads no private type of the kernel
- [ ] #3 The keys follow the key rule: h j k l w b e 0 ^ $ gg G only move, + - change the main value, K describes, Esc cancels, the keys of the view are on <localleader>. Evidence: real-key tests, and :keys of the view lists them
- [ ] #4 paw.graph.of(owner) and paw.graph.project() give nodes and wires and have connect, disconnect, export and import. Each change is one undo step with a message of what it did, and a refused wire says why (the types of ADR 0028 when TASK-317 has landed). Evidence: Lua tests with real keys and u
- [ ] #5 The mixer view is the graph filtered to strips, buses, sends and master, drawn as columns, and its golden screens of TASK-312.6 stay equal. Evidence: the golden screens of the mixer pass unchanged
- [ ] #6 Export of a part graph writes chain text 2 (the form of TASK-312.5) and import reads it, with the errors with line numbers. Evidence: a round trip test
- [ ] #7 A key stays well under 100 ms on a project of 200 parts (bench row). Evidence: a bench/ row with the numbers and the spread
- [ ] #8 Docs: a reference page of the graph view, the how-to to route a part, and the keys pages are true. The stale-docs search is in the report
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
2026-11-30: a builder does the design step (AC1) on branch task-318-graph-view; the build waits for the owner.

2026-11-30: AC1 design reported (backlog/docs/designs/graph-view.md, ADR 0089 proposed). Waits for the owner's answers to the 9 questions of part 13 before the build.

2026-11-30: decisions of part 13 final (as recommended), ADR 0089 accepted. Build started.

2026-11-30: build reported (ACs 2 to 8 with evidence). In review.

2026-11-30: review: fix first (stale layout after a rename or a new lane; \c docs; import undo and missing file). Sent back; then the lane wires of CV after its merge.

On main in merge c99503c2f7bd (2026-11-30), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

---
id: TASK-316.2
title: >-
  RD-2: producer nodes and store wires, paw.render of a wire or a take,
  re-derive, detach, stale marks and the script head
status: Done
assignee: []
created_date: '2026-11-30T09:37:00Z'
updated_date: '2026-11-30T17:29:00Z'
labels:
  - agent:builder
  - render
  - bundle
milestone: m-17
dependencies:
  - TASK-316.1
  - TASK-312.5
parent_task_id: TASK-316
ordinal: 733000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Second step of TASK-316 (RD). Design: architecture/decisions/0025, 0028, 0034 (lane heads), architecture-plan.md V2.7 step 7, lane-heads.md part 13 (RD row). The model of the part graph has Arrow::Store (crates/paw-core/src/model/graph.rs); no producer node writes a lane yet. paw.render today renders a project to a file (runtime/lua/paw/render.tl); the new form must not break it.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A producer is a node of the part graph, and a store wire (a => lane) from it feeds a lane. A lane fed by a store wire is a derived lane: its takes are derived until the user renders one. Chain text 2 reads and writes the node and the store wire, and :w applies it as one undo step. Evidence: Rust test of the model and of the text round trip, and a Lua test of :e paw://part/<name>/devices with a store wire
- [ ] #2 paw.render(what, opts) accepts a wire, a node output, a stack prefix or a derived take, and makes a lane or a source take with provenance. A string first argument keeps today's render to a file (paw.render(path, opts)), with its tests unchanged. Evidence: Lua tests for each form of what, and the old render tests still pass
- [ ] #3 The render of a derived take (:lane.render) makes a source take that is editable and keeps its provenance (from), in one undo step, and says what it did. An edit of a derived take is refused (the kernel lock of the first step) and the message names :lane.render. Evidence: a real-key test with u
- [ ] #4 When the source of a derived take changes, the take shows a stale mark in the head (piece bake: fresh, stale, progress, absent) and in K. Nothing re-bakes by itself. Re-derive as a new take adds a derived take with the new provenance, keeps the old take, and is one undo step. Evidence: real-key test: edit the source, see stale, re-derive, u
- [ ] #5 :lane.detach cuts the provenance of a derived lane or take: the take becomes a source take with no link, and its producer is not run again. Evidence: a real-key test with u, and a test that detach on a lane with no provenance says so
- [ ] #6 paw.producers.define takes head: the pieces bake and source and the head script (lane-heads.md parts 6 and 8.3) draw a derived lane, with golden screens at 80 by 24 and 120 by 40. The same view serves the terminal and the window (one scene). Evidence: golden screen tests, and the screens in the report
- [ ] #7 Docs: a how-to page for a derived lane and its render, the reference of paw.producers and paw.render, and the explanation page of takes tell the true state. The stale-docs search is in the report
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
2026-11-30 from RD-1: the refusal of the kernel lock (model/provenance.rs refusal) names only commands that exist; when RD-2 builds :lane.detach, add it to that message and to docs/reference/takes.md. paw.takes.recipe is now paw.takes.provenance.

2026-11-30: builder started.

2026-11-30: reported; ACs 1 to 7 met by its evidence, ADR 0091 proposed. In review.

On main in merge e512b0ddfec9 (2026-11-30), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

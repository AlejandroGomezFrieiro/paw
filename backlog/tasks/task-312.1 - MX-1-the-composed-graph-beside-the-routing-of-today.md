---
id: TASK-312.1
title: 'MX-1: the composed graph beside the routing of today'
status: Done
assignee: []
created_date: '2026-11-29T14:07:00Z'
updated_date: '2026-11-29T18:13:00Z'
labels:
  - agent:builder
  - mix
  - bundle
milestone: m-17
dependencies: []
references:
  - architecture/decisions/0059-a-port-of-the-part-graph-is-a-closed-enum.md
parent_task_id: TASK-312
priority: high
ordinal: 504000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Bundle of TASK-312 (MX). Design: backlog/docs/designs/mix-as-nodes.md, part "The composed graph beside the routing of today". ADRs 0051 to 0055.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 `crates/paw-core/src/model/graph.rs` has the types of [the part graph and the head node](#31-the-part-graph-and-the-head-node) (`PartGraph`, `Node`, `Body`, `Strip`, `Inserts`, `SendNode`, `Vca`, `Io`, `Wire`, `PortRef`, `End`, `Arrow`, `NodeId`), with doc comments. No field of `Part` changes yet.
- [ ] #2 A function gives the part graph of a part of today, by the table of [what moves](#53-what-moves) and the rules of [old projects](#54-old-projects). A unit test covers each row of the table.
- [ ] #3 `crates/paw-core/src/sync/compose.rs` has `compose(project, was)`, which keeps the piece of each part that `Arc::ptr_eq` finds the same, and `ComposeStats`.
- [ ] #4 A property test of random projects: the edges (output, sends with their level and `pre`, keys, outs), the order and the gains of `compose` equal those of `routing_of`, `build_schedule` and `mix()`.
- [ ] #5 A property test of random edits: `compose(p, Some(was))` equals `compose(p, None)`.
- [ ] #6 A count test on 200 parts: a sync with no change composes 0 parts, a fader change 1 part and no order, an output change 2 parts and one order.
- [ ] #7 The corpus of the render gate gets the eight songs of [how the render-equality gate proves the same bits](#43-how-the-render-equality-gate-proves-the-same-bits), with hashes made on this code, and `tools/render-gate.sh` passes.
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
PO 2026-11-29: built, waiting for the merge (in the merge chain now).

Merged on main 2026-11-29 (0a05258d) after the full suite; one guide test fixed at the merge (paw.messages is a module).
<!-- SECTION:NOTES:END -->

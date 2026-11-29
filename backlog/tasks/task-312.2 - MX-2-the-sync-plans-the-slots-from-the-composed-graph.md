---
id: TASK-312.2
title: 'MX-2: the sync plans the slots from the composed graph'
status: Done
assignee: []
created_date: '2026-11-29T14:07:00Z'
updated_date: '2026-11-29T20:54:00Z'
labels:
  - agent:builder
  - mix
  - bundle
milestone: m-17
dependencies:
  - TASK-312.1
  - TASK-418
  - TASK-413
parent_task_id: TASK-312
priority: high
ordinal: 505000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Bundle of TASK-312 (MX). Design: backlog/docs/designs/mix-as-nodes.md, part "The sync plans the slots from the composed graph". ADRs 0051 to 0055.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The sync gives one slot to each strip, bus and master node of the composed graph. A group has the slot of its bus, a VCA has none, and the master of the song has slot 0.
- [ ] #2 `mix()`, `vca_lanes()`, `routing()` and the loops of `inputs()` over all parts go. `SetMix` goes only to slots whose gain, pan, mute or audibility changed, and `SetSchedule` only when compose built the order.
- [ ] #3 `removed_parts` costs the number of parts, and `deliver_clips` runs only for the parts that changed.
- [ ] #4 The clips of a slot are those that `Part::plays` keeps. A test: a lane with two takes plays only the active take.
- [ ] #5 A frozen part plays its file and its feeders are held, as today. The master of a nest feeds the head of its host part, and a stem plays the head of its part.
- [ ] #6 `tools/render-gate.sh` passes with no change of `tests/render-gate/hashes.sha256`.
- [ ] #7 A render on 1 and on 16 threads gives the same bytes, and the test of no allocation passes, with a case for a bus slot and for gains with VCAs.
- [ ] #8 The count tests of [the count tests](#92-the-count-tests) pass. `bench/RESULTS.md` has `bench/edit.lua scale 200` and `scale 1000` before and after, with the spread.
- [ ] #9 `MAX_PARTS` is `MAX_SLOTS`. The graph of each corpus song is a snapshot of chain text.
- [ ] #10 DP1: each domain of the sync (mix, routing, plans, latency, schedule, inputs) owns its last-sent record and its reconcile step, in its own file. sync() runs the domains in one declared order (parts, devices, schedule, removals last), written in code, not in comments. Pass goes. A new domain adds one file and one line of the order.
- [ ] #11 DP1: a test of one domain builds a context of that domain only, not the whole SyncCtx.
- [ ] #12 DP2: one engine-side module owns the engine's copy of the project and builds the SyncCtx. The live sync and the offline render (render.rs, offline.rs) go through it. The five hand-built SyncCtx go. 'Keep this device state in every copy' (readback, devices) is one call, not lock-step writes in four places.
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
From the MX-1 review (2026-11-29), MX-2 must:
1. Remove the cfg(test) gates on mod graph (model.rs) and mod compose (sync/mod.rs). Accept ADR 0059. Drop the Today::of full pass once possible; the props helper agrees() is the bridge to retire with routing.rs.
2. Keep the made node ids (1<<63 | part<<12 | place) private: Lua numbers lose bits above 2^53. Use a smaller range before any id crosses paw.api or JSON.
3. Give a VCA no slot and no SetSchedule entry (ADR 0053). Today a VCA has a no-op slot, so the slot count changes.
4. Handle loops and loop breaking: the generator never makes one.
5. Plan the engine from edges, order and mix. Move the Entry conversion out of the test helper composed into the sync.
6. Read takes parent and nest from Part: MX-3 must move them into the graph.
7. Widen the generator: nests and stems, clip parts as send targets, VCAs as outputs, MIDI outputs, frozen parts, master solo, pairs above 4.
8. Add render-gate songs: a muted VCA, a soloed bus, a send into a nest, a loop.
9. Add the count test: an output that moves from X to Y re-reads 3 parts.
10. Compose ignores Store wires; MX-4 and CV keep that rule.
Soft: one device-JSON helper (3 copies), one Role (2 copies).

Deepening (DP1, DP2) folded in on 2026-11-29, owner: do it inside this bundle, because MX-2 rewrites the sync. Deepening review 2026-11-29: https://claude.ai/artifact/BA73QsK4AiRK7GWpSBTYz9, candidates 1 and 2.

2026-11-29: an agent builds this on branch task-312.2-*.

2026-11-29: the builder reports ACs 1-8 and 10-12 met; AC 9 partly (a snapshot of a Rust fixture, not of the corpus songs). Render gate the same bytes on 1 and 16 threads; edits at 1000 parts faster. ADR 0068 proposed (sync domains and the Mirror). An opus review runs.

2026-11-29 review: merge, no hard findings (deletes, output moves, latency, solo, take switch, undo and the compose cache key traced). Before the merge the builder merges main, removes new plain comments, frees the device slots of a strip that becomes a VCA, adds count tests for a deletion and a VCA, and fixes ADR 0068's text. Later (MX-3 notes): a session refusal of an audio output to a VCA is a choice for MX-3.

2026-11-29: the items before the merge are in (5139f5d4, main merged c7c7ae7c): new comments removed, a strip that becomes a VCA gives back its device slots (count test), a count test for a deletion, ADR 0068 text. Merge checks run.

2026-11-29: merge checks failed on tests/scope.lua ':export stems shows a plan of one file per group' (the plan does not list the members of a group), every run; sent to the builder. The other failures: the known load-dependent Rust test (TASK-456), and Vale on bench/RESULTS.md (old lines of a dated log).

2026-11-29: the stems test failed only because it read the screen and a long TMPDIR cut the plan line at 120 columns (it fails on main the same way); it now reads paw.export.plan (926b84d5); the product code is unchanged. MX-2 merges after marks B frees the merge tree.

2026-11-29: merged into the merge tree on top of marks B (ff0bd6bc); merge checks run again.

On main in merge ff0bd6bc (2026-11-29), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

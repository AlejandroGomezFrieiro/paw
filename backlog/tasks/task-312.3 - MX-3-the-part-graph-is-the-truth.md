---
id: TASK-312.3
title: 'MX-3: the part graph is the truth'
status: Done
assignee: []
created_date: '2026-11-29T14:07:00Z'
updated_date: '2026-11-30T08:36:00Z'
labels:
  - agent:builder
  - mix
  - bundle
milestone: m-17
dependencies:
  - TASK-312.2
parent_task_id: TASK-312
priority: high
ordinal: 506000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Bundle of TASK-312 (MX). Design: backlog/docs/designs/mix-as-nodes.md, part "The part graph is the truth". ADRs 0051 to 0055.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 `Part` has `graph: Arc<PartGraph>` and no field of the mix. `Project.master` is the root part, its head is the master node, and `MASTER_ID` goes.
- [ ] #2 `validate` checks each graph: one head at most, ends that resolve, no cycle in the project, no wire from a VCA to a VCA, each wire in the part of its `to` end, and no wire across the edge of a nest. A refused edit changes nothing, and its message names the wire.
- [ ] #3 The default output of [where a strip goes: the default output](#35-where-a-strip-goes-the-default-output). `paw.groups.make` sets only `parent`. A test of P5: a member of a group with a wire to the master shows `→ Master`, and the group sums the others.
- [ ] #4 The files of [the files](#5-the-files): `devices.chain` for each part and `master/devices.chain`, `part.json` with no key of the mix and no `graph`, no `devices.json`, the `.state` files beside the text. The golden test of the folder changes, and the converter has a golden test on a fixture of today's folder.
- [ ] #5 The API of [each change of a contract](#83-each-change-of-a-contract) (`part_get`, `part_set`, `node_get`, `node_set`, `wire_add`, `wire_remove`, `paw.graph.of`, `OwnerRef::Node`, the part objects of Lua), and `paw --clean --no-plugins -l tools/apidoc.lua check` passes.
- [ ] #6 `groups.tl`, `vca.tl`, `routes.lua`, `freeze.lua` and the commands `:send`, `:part.output`, `:group`, `:vca.*` write nodes and wires, and `:bus.new` and `:group.sum` exist. Each action is one undo step and says what it did. Tests with real keys for `<Space>tg`, `<Space>tv`, `<Space>ts` and `<Space>to`, with `u` after each.
- [ ] #7 The core reads no `meta.vca`, `meta.vcas` or `meta.group_head`. `meta.frozen` stays.
- [ ] #8 The golden test of the graphs of the corpus replaces the property test of MX-1.
- [ ] #9 The render gate passes with no new hash, and so does the full suite. The pages `project-files.md`, `routing.md`, `about-groups-and-vcas.md`, `lua-objects.md` and the API reference tell the new model, and the report gives the search for the old words.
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
2026-11-29, from MX-2: before compose/reference.rs goes, give a way to write the graph of each Lua corpus song as chain text (a Lua API or saved fixtures) and snapshot them (the rest of MX-2 AC 9); and widen the property-test generator of compose (MX-1 review note 7).

2026-11-29: a builder builds it on branch task-312.3-mx3-graph-is-truth, after MX-2 merged, step by step with each step committed when green.

2026-11-29: partial: two green steps (Part holds graph: Arc<PartGraph>, the mix fields on a head strip with the part's id, files and API unchanged; the 11 mix songs of the corpus as saved folders with a golden compose test). Full suite and render gate pass. Criteria 2-7 and 9 remain. ADR 0070 proposed. Decision: validate will refuse an audio output into a VCA. An opus review of the partial runs; after its merge a fresh builder takes the rest (the builder's order: roles, wires and MASTER_ID into the stored graph with groups.tl and vca.tl on the node API; validate; devices.chain and the converter; delete reference.rs and props.rs; docs).

2026-11-29 review of the partial: merge, no hard findings (the saved format is the same, every reader goes through the head accessors, change detection holds). For the next branch: three places set a part id with no follow_id (save.rs:412, promote.rs:126, document/nests.rs:319), so a copy keeps the head id of its source; make Part::id private with set_id; a test that fails without follow_id; inserts and automation mode in the golden text; read accessors where chain_mut/devices_mut only test; inserts_mut's expect becomes an error before VCA or master heads. Merge checks run.

2026-11-30: the first two steps are on main (25eae522); ADR 0070 accepted. A fresh builder continues on branch task-312.3-mx3b-graph-is-truth: the review findings first, then the rest of the criteria.

2026-11-30 partial 2: the review findings of partial 1 fixed; step a1 (head roles and VCA control wires in the stored graph, made from the meta marks at load; API node_get, node_set with role, wire_add, wire_remove, part_get().graph, paw.graph; groups, vca, nest, mixer, query, snapshots, templates on it); step b (validate_mix refuses sound into a VCA and control wires from a non-VCA). Render gate identical, full suite 195/195. Behavior: a part with devices cannot become a VCA; an old VCA with pan, devices or an automation mode loses them at load. ADR 0073 proposed. Left: a2 (outputs, sends, MIDI output as wires), a3 (MASTER_ID), c (devices.chain), d (delete reference.rs and props.rs, docs). An opus review of partial 2 runs.

2026-11-30 review of partial 2: merge, no hard findings. Before the merge, one small round: drop a VCA wire to a missing or non-VCA id at load with a message (it blocked every routing edit); tell the user what a VCA lost at load and refuse pan, devices, automation mode and attributes on a VCA; a stamp cache for the mixer's VCA reads; two doc fixes; a byte test of each corpus folder.

2026-11-30: the small round is in: load drops a control wire from a non-VCA with a problems line; load names what a VCA loses, and pan, automation mode and attributes are refused on a VCA with a message (mixer keys and :automation show it); paw.graph and paw.vca keep reads per event stamp; each corpus folder saves back byte for byte. Partial 2 merged in the scratch tree with a subject that keeps the ticket open; merge checks run. Left: a2, a3, c, d.

2026-11-30: partial 2 merged (3fc5c7bb63) with a fix in the merge (the paw-mcp reference did not list api/graph.rs; the builder had not run nextest on paw-mcp). ADR 0073 accepted. A third builder takes a2 (outputs, sends, MIDI output as wires), a3 (MASTER_ID out, compose reads part.graph), c (devices.chain and the converter), d (delete the compose oracles, docs) on branch task-312.3-mx3c-graph-is-truth.

2026-11-30 partial 3 (step a2): Part has no output, sends or midi_output fields; a send is a send node, an output and a send's wire are stored in the target part's graph, a MIDI output is an io node; routes move to their targets at load, dropped routes are reported; files keep the same form; wire_add/remove and node_set/get take routes and send level/pre; part.changed has nodes; routing edits check graphs with no project copy. Render gate identical, full suite passed. ADR 0075 proposed. Left: a3 (MASTER_ID), c (devices.chain), d (delete compose oracles), docs, AC 6 (:bus.new, :group.sum); lane_set moves to MX-4. An opus review runs.

2026-11-30 review of partial 3: send back, two hard findings: a bus whose members route to it by default can become a VCA, and the members move to the master with no message (main refused it); wire_remove cannot remove a stored wire into the master or a nest master. Soft: lazy routes in the part view (O(N^2) now), part.changed on removal and on default output changes, the undo detail names the part that changed, drop a member's wire that becomes the default, doc and test-name fixes, two ADR 0075 points. The same builder fixes.

2026-11-30 fix round of partial 3 in: a group with a member that plays into it by default cannot become a VCA; wires into the master or a nest master are added once and removed; part.changed from the change of each turn's routes; the undo detail names the part that changed; outputs equal to the default are dropped on group removal or role change; lazy routes in part_get; ADR 0075 points. A short opus review runs.

2026-11-30 review of the fix round: merge, no hard findings. For the next builder: gate rerouted_since on a change of a part's graph, parent or role; one predicate for tidy_output and tidy_outputs; a test of part.changed for a part with no slot (a nest part); rename the Lua test 'a new output tells both parts'. Partial 3 merged in the scratch tree; merge checks and nix flake check run.

2026-11-30: merge check and nix flake check failed on clippy: validate and validate_mix are used only by tests since the routing edits use check_feed and check_role (the builder ran clippy with --tests, which hides it). Fixed in the merge by gating them to tests. Open for the next builder: load does not check the mix rules (no validate_mix in Project::validate); decide whether it should, and what a file that breaks them does (open with problems, as for dropped routes, not a refusal). Checks run again.

2026-11-30 partial 3 merged (f782bd55de) with the clippy fix in the merge; nix flake check passed on main. ADR 0075 accepted, 0073 superseded in part. Left: a3 (MASTER_ID, compose reads part.graph, graph/today.rs goes), c (devices.chain and the converter), d (delete the compose oracles, widen the generator), the docs (project-files.md, about-groups-and-vcas.md, lua-objects.md), AC 6 (:bus.new, :group.sum, real-key tests), whether load checks the mix rules, and the four soft points of the last review.

2026-11-30: a fourth builder takes the soft points, a3, c, d, the docs and AC 6 on branch task-312.3-mx3d-graph-is-truth.

2026-11-30 partial 4: the four soft points; step a3 (MASTER_ID and graph/today.rs gone; compose reads only part.graph; root parts have a stored Master head; End::Lane gone); load drops each wire that breaks the mix rules with a problems line and opens the file (ADR 0076 proposed); compose/reference.rs and the comparison property deleted, the incremental property widened; :bus.new with a real-key test; :send finds the master by role. Render gate identical. Left: step c (devices.chain), :group.sum (needs folders: a new ticket), AC 6 key tests, docs. An opus review runs.

2026-11-30 review of partial 4: send back, one hard finding: compose drops side-chain keys and output pairs from every Master head, so a subproject master no longer feeds a key or an output pair (main dropped only the song master); no test covered it, since the oracle is gone and the property compares compose with itself. Soft: keep the refusal of a non-0 song master while Lua sites still read id 0; the gate comment about fader moves; the stored role of a nest master. The same builder fixes.

2026-11-30 fix round of partial 4 in: compose drops keys and output pairs only for the song master (a test with a fixed snapshot for a subproject master key and output pair); a song master with an id other than 0 is refused again; a nest master stored as a bus or VCA loads as a master with a problems line; ADR 0076 points. Merged in the scratch tree; merge checks and nix flake check run.

2026-11-30 partial 4 merged (bb4c5b97de), merge checks (only the Rust flake) and nix flake check passed. ADR 0076 accepted. Left: step c (devices.chain as the saved form and the converter of old folders, AC 4), the real-key tests of AC 6 (<Space>tg, tv, ts, to with u), the docs (project-files.md, about-groups-and-vcas.md, lua-objects.md). :group.sum is TASK-464; the id-0 readers are TASK-465.

2026-11-30: a fifth builder takes step c (devices.chain as the saved form, the converter, the golden test), the AC 6 key tests and the docs, on branch task-312.3-mx3e-devices-chain.

2026-11-30 report of step c: each part folder saves its part graph as devices.chain (head, devices with every field, sends, MIDI output, the wires that end in the part); part.json keeps no mix key; old folders convert; a parse error refuses the load with file and line; the 11 corpus folders round-trip as the same bytes; render gate identical; AC 6 key tests with u; docs. ADR 0077 proposed. An opus review runs.

2026-11-30 review of step c: send back, two data-loss findings: a split with no branches reads back as a phantom device; in an old-form folder a partial :w writes one part's devices.chain but not the target's, so outputs and sends are lost at the next open. Soft: the stamp per part (quadratic, empties caches), param keys ending in .json, a VCA wire into an outside part, id casts. The parse-error policy stays: refuse the load with file and line (ADR 0077 supersedes the opens-silent bullet of 0054). The same builder fixes.

2026-11-30 fix round of step c in: an empty split saves with branches=0; a partial save of an old folder writes every part's devices.chain (real :w and :wa test on a corpus copy); the soft points with tests; ADR 0077 supersedes the opens-silent bullet of 0054. Merges after the takes branch, which touches the same folder code.

2026-11-30: merged in the scratch tree on top of the takes change (one conflict in the folder reader: both the problems argument and the links kept); full merge checks, then the queued flake check.

On main in merge b3fd5c00178 (2026-11-30), set Done by tools/board-sync.sh.

2026-11-30 step c merged (b3fd5c00178) with TASK-448; full merge checks passed except the known Rust flake; nix flake check passed through the queue. ADR 0077 accepted (supersedes in part 0054 and 0071). MX-3 done; :group.sum is TASK-464.
<!-- SECTION:NOTES:END -->

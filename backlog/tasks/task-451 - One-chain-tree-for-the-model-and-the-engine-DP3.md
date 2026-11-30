---
id: TASK-451
title: One chain tree for the model and the engine (DP3)
status: Done
assignee: []
created_date: '2026-11-29T17:52:00Z'
updated_date: '2026-11-30T10:43:00Z'
labels:
  - agent:builder
  - devices
  - deepening
milestone: m-10
dependencies:
  - TASK-312.2
priority: high
ordinal: 715000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Deepening review candidate 3. Deepening review 2026-11-29: https://claude.ai/artifact/BA73QsK4AiRK7GWpSBTYz9. sync/chains.rs copies the model's chain into a second tree in paw-engine/src/plan.rs and maps each split kind to a Splitter; the select index rule and the default crossovers live in the sync. A new split kind edits kinds.rs, chain_schema.rs, chains.rs and plan.rs. Make one chain tree type in the shared crate of value types (ADR 0033), used by the model and the engine compiler, with one table from a kind to its schema, rules and engine splitter. After MX-2, because both change plan.rs.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 plan::Tree and the copy in Walk go: the engine compiles the shared tree. Walk only resolves device ids to slots and latency.
- [ ] #2 A new split kind is one table row and one engine branch. A test adds a split kind in a test build and touches no other file.
- [ ] #3 Chain tests compile a tree with no Session. tools/render-gate.sh gives the same hashes.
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
2026-11-30: a builder takes it on branch task-451-one-chain-tree.

2026-11-30 report: the chain tree, ids and the kind table move to paw-types; the engine compiles the shared tree (plan::compile); plan::Tree, the sync Walk and sync/modulation.rs go; the sync sends no plan when the Program is equal. Render gate identical; full suite passed. ADR 0079 proposed. The branch also edits two rust-skills rules: they stay out of the merge (agents do not edit skills); the diff is kept for the owner. An opus review runs.

2026-11-30 review: merge, no hard findings (every kind, latency, taps, modulation and Program equality checked against the deleted code). Merged without the branch's two rust-skills edits (kept for the owner) and without one plain comment. Soft points in TASK-469. Full merge checks and the queued flake check run.

On main in merge b7578441531 (2026-11-30), set Done by tools/board-sync.sh.

2026-11-30 merged (b7578441531): merge checks passed except the known Rust flake (the mcpscore audit could not reach PyPI); flake check passed. ADR 0079 accepted; 05, 06, 08 updated. The skills lines that name Walk and SplitRegistry wait for the owner.
<!-- SECTION:NOTES:END -->

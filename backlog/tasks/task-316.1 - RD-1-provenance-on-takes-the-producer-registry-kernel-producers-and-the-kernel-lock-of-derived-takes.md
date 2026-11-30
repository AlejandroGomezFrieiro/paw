---
id: TASK-316.1
title: >-
  RD-1: provenance on takes, the producer registry, kernel producers and the
  kernel lock of derived takes
status: Done
assignee: []
created_date: '2026-11-30T09:37:00Z'
updated_date: '2026-11-30T12:43:00Z'
labels:
  - agent:builder
  - render
  - bundle
milestone: m-17
dependencies:
  - TASK-312.3
parent_task_id: TASK-316
ordinal: 732000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
First step of TASK-316 (RD). Design: architecture/decisions/0025 (render with provenance), 0074 (derived takes are read-only), 0078 (takes are Clip.takes in the kernel); architecture-plan.md V2.2 (Provenance, Recipe, Kept, Tier, Producer), V2.3 (ProducerFamily). Today a derived take holds a placeholder recipe {producer, source, stamp} on ClipTake (crates/paw-core/src/model/takes.rs), and the lock is only in the handles of the roll (Clip:locked). This step puts the real record and the lock in the kernel and gives producers of tier kernel. Bake-tier producers, store wires and keys are in the next steps.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A derived take keeps a provenance record on ClipTake in the kernel: producer kind, version, params, inputs, a 128-bit hash of the source (SourceHash) and the seed. It replaces the placeholder recipe {producer, source, stamp}. Evidence: Rust test of the record, and a folder round trip test in session/folder.rs (save, load, equal)
- [ ] #2 Freshness is computed and never stored: fresh, stale (the source hash differs from the kept one) or absent (no entry for the producer kind). paw.takes.stale and paw.takes.recipe read the kernel record. Evidence: Rust tests for the three states, and a Lua test that edits the source clip with real keys and sees the take go stale, then u makes it fresh again
- [ ] #3 paw.producers.define(kind, spec) registers a producer kind with tier (live, kernel or bake), ports, span(input), run (kernel tier), job (bake tier), controls and head. An invalid spec is refused with a message that names the field. ProducerFamily ABSENT is Keep: a take whose producer is not loaded keeps and plays its last result and shows absent. Evidence: a Lua test with a stub producer defined in the test, and a test that unloads it
- [ ] #4 The kernel refuses each edit of the content of a derived take, from any caller: api.clip_set_notes, trim of the take content, takes_set and the other clip_* writes. The error gives the reason and names :lane.render and :lane.detach. The handles of the roll keep their message. Evidence: a Rust test of each refused edit, and a Lua test that calls the API directly on a clip that plays a derived take and gets the error
- [ ] #5 A derived take plays its kept result and makes no new sound by itself: opening a project never runs a producer (ADR 0048 gate). Evidence: a test that opens a project with a stale derived take and checks that no job starts
- [ ] #6 A proposed ADR records the provenance on ClipTake (not on a lane Take) as a deviation from ADR 0025 and 0078, and says what replaces the placeholder of ADR 0074. The architecture sections that tell about takes and derived takes are listed in the report under Changes for the orchestrator. The stale-docs search (docs/, README, bench/, .claude/skills for recipe, derived take) is in the report
- [ ] #7 A producer of tier kernel makes a derived take through run, in one undo step, by the API call paw.takes.derive(clip, producer, params). The jobs of one turn share a budget of 50 ms counted as work steps of the job, not as clock time: a stub job of many steps spreads over turns. Evidence: a sealed test with the manual clock that shows the turns and that the kernel thread does not wait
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
2026-11-30: a builder takes it on branch task-316.1-rd1-provenance.

2026-11-30 report: provenance on ClipTake, freshness computed, paw.producers with kernel-tier jobs on a step budget, the kernel lock in edit_then; ADR 0082 proposed. The agent stopped (by accident) before its full suite ended: the suite runs at the merge. Opus review runs.

2026-11-30 review: send back. A link spread could write into a derived take after the kernel check (an edit of a linked sibling). Soft: step(0) could hang a kernel turn; messages named commands that RD-2 builds; paw.takes.recipe renamed provenance; a dead field. Decisions: the 256-bit source hash is accepted; messages name only commands that exist. A builder fixes it on the same branch.

2026-11-30 review: send back. A link spread could write into a derived take after the kernel check (an edit of a linked sibling). Soft: step(0) could hang a kernel turn; messages named commands that RD-2 builds; paw.takes.recipe renamed provenance; a dead field. Decisions: the 256-bit source hash is accepted; messages name only commands that exist. A builder fixes it on the same branch.

2026-11-30 send-back done: the lock check runs after the link spread (test with link, derive, edit the sibling); a step counts at least 1; messages name only commands that exist (:lane.render exists, kept); paw.takes.recipe is paw.takes.provenance; kinds_list gives the tier. Full suite passed. Merges after TASK-467.

2026-11-30: in merge checks with TASK-459, then a flake check.

On main in merge 47ac9a24559 (2026-11-30), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

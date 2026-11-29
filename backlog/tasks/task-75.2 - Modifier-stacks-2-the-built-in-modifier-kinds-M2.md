---
id: TASK-75.2
title: 'Modifier stacks 2: the built-in modifier kinds (M2)'
status: Done
assignee: []
created_date: '2026-11-23T16:02:00Z'
updated_date: '2026-11-29T18:13:00Z'
labels:
  - nondestructive
  - midi
  - bundle
  - agent:builder
milestone: m-10
dependencies:
  - TASK-75.1
references:
  - architecture/decisions/0014-generic-modifier.md
  - architecture/decisions/0022-modifier-stack-ux.md
  - >-
    architecture/decisions/0057-modifier-kinds-are-a-kind-family-run-by-the-kernel.md
parent_task_id: TASK-75
priority: medium
ordinal: 540000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Bundle M2 of backlog/docs/designs/architecture-plan.md V2.11 (phase 3). The built-in kinds of ModifierFamily after transpose and velocity (quantize, humanize, arpeggiate, velocity curve and the others of midi-modifier-stacks.md), in Rust, each with its schema, on the Stack of M1. Merge it before M3: both change model/modifiers.rs.

This ticket has a title and a description only. The product owner adds the acceptance criteria when its phase starts, from backlog/docs/designs/architecture-plan.md and the ADRs in the references. One Opus agent does the bundle.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Each built-in kind (quantize, humanize with a seed, arpeggiate, velocity curve, and the others that midi-modifier-stacks.md names for the first release) is a ModifierFamily kind in Rust with its ParamSchema and its summary text for K
- [ ] #2 Each kind has a Rust test of its result on fixed notes, and a test that the result is the same bytes on two runs (the seed is a field)
- [ ] #3 The stack of a clip runs the kinds in order; an entry that is off is skipped; undo of a change to an entry is one step
- [ ] #4 The pure transforms of paw.notes that the same job did (quantize, humanize) call the kinds, with no second copy of the code
- [ ] #5 Docs and the key reference name each kind; the stale-docs search is in the report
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

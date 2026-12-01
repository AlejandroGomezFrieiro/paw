---
id: TASK-317
title: 'Types at ports: properties checked, converters inserted, clear refusals (TY)'
status: Done
assignee: []
created_date: '2026-11-23T16:02:00Z'
updated_date: '2026-12-01T00:20:00Z'
labels:
  - agent:builder
milestone: m-17
dependencies:
  - TASK-312.3
references:
  - architecture/decisions/0028-typed-lanes-and-converters.md
priority: medium
ordinal: 575000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Bundle TY of backlog/docs/designs/architecture-plan.md V2.7 step 8 (phase 5). Ports declare the stream type that they need (base kind plus properties). paw inserts a converter when one exists, or refuses with a message that names the missing property (ADR 0028). Live converters are built-in devices with no allocation (mono, stereo; V2.16 P6); others are tier bake. TASK-240 (wide buses) builds on the channels property.

This ticket has a title and a description only. The product owner adds the acceptance criteria when its phase starts, from backlog/docs/designs/architecture-plan.md and the ADRs in the references. One Opus agent does the bundle.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A port declares the type that it needs (a base kind and properties as a ParamSchema). Wires and lanes get a type from the stream of the clip kind plus the lane's properties. Evidence: Rust tests of the type of each built-in kind (midi, audio, curve, state)
- [ ] #2 A wire between two types that differ gets a converter when one exists: the built-in live converters mono and stereo are devices that allocate nothing on the audio thread, and other converters are tier bake. A refusal names the missing property, for example the channels. Evidence: a test for each refusal message and for each built-in converter, and the check for no allocation on the audio thread
- [ ] #3 The refusal comes from the kernel for every way to make a wire (the keys, the chain text, paw.graph, an import). Evidence: one test for each way, with the same message
- [ ] #4 The chain text 2 and the chain schema show the types. Evidence: a round trip test of a text with a converter
- [ ] #5 TASK-240 can read the channels property of a bus. Evidence: a test of a stereo lane into a mono bus that inserts the converter
- [ ] #6 Docs and the architecture sections are true; the stale-docs search is in the report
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
2026-11-30: builder started (free slot after RD-3).

2026-11-30: reported; ADR 0098 proposed. Decided: the x mark before Enter is a follow-up (m-18); a mono lane sums its clips with TASK-240. In review.

2026-11-30: review: fix first (feeds into the master or a nest master are never type-checked). Decided: fade the mono switch while playing; the group default output check comes in here. Sent back.

2026-11-30: master feeds now checked; mono switch fades; a failed edit rolls back. Sent back: run the feed check only on edits that can change a feed; show the rollback cost per key; a bench of a note edit on 200 parts.

2026-12-01: second fix round done (feed check only when a feed can change; rollback reuses the Arc copy; bench note add p50 ~0.35 ms dev build). Merge queue after TASK-445.

On main in merge a21520c07e82 (2026-12-01), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

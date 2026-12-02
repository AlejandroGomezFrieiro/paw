---
id: TASK-562
title: 'Seam: the other API areas return typed values'
status: Done
assignee: []
created_date: '2026-12-01T17:00:00Z'
updated_date: '2026-12-02T08:07:00Z'
labels:
  - agent:builder
  - architecture
milestone: m-22
dependencies:
  - TASK-561
priority: medium
ordinal: 830000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
ADR 0118 after the tracer: move the remaining api/*.rs areas and scene.rs, fs_api.rs, toml_api.rs, tempo_api.rs, measure to typed results and arguments by the tracer's pattern; split into parallel tickets by area at start if large. After the last area, apidoc check refuses a // @return comment in api/, and the hand records that mirror Rust leave types.tl.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 No // @return in crates/paw-core/src; apidoc check refuses one
- [ ] #2 types.tl keeps only shapes that only Teal has
- [ ] #3 Full suite, apidoc check, tlcheck, render-gate pass
- [ ] #4 Folded from TASK-96: the schemas of the typed areas come from schemars; the hand schemas of those areas are gone
- [ ] #5 Folded from TASK-96: the paw-mcp protocol tests pass; a test checks that a schema lists the fields of its struct
- [ ] #6 Folded from TASK-96: one ParamSchema (JSON Schema words, unit, stream, main) that schemars gives for built-ins; the chain host schema and the Teal ParamSpec use it
- [ ] #7 Folded from TASK-96: an unknown key in a patch gives a clear error that names the key, in each typed area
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
2026-12-01 PO: starts after TASK-561 merges. Order inside: the areas that extensions call most first. Split by area at start only if the area count passes about six.

2026-12-01: owner: TASK-96's open criteria fold into the seam work (ADR 0118).

2026-12-01: rules from the TASK-561 tracer and its review: (1) one functions! block per area file, <area>::signatures in api::signatures; (2) /// docs only; (3) Raw only for a function with two forms, given in /// @type lines; (4) keep the value count (Many = 2, Last drops a nil): diff api.d.tl before/after per function and justify each change; (5) bench serde-vs-hand only for hot functions (notes, peaks, columns); (6) x-teal and hand records need a reason; give KindData, ClipContentData, Signal, MediaRef, Timeline schemas so ClipOpts/CustomSet/CustomContent lose their hand records; (7) apidoc check refuses // @return and // @param in a typed area, from the first area done; (8) an area over ~100 functions splits; (9) filter @type lines from the paw-mcp reference; (10) Peak keeps its name (newtype with a schema); (11) run tools/mcpscore.sh --changed-since main.

2026-12-02: builder spawned.

2026-12-02: the m-23 row functions are typed by its pattern; R1 (TASK-587) starts after the area of clips and parts is typed.

2026-12-02: partial delivery on branch task-562-seam-typed-api-areas (404dae1, 00f815a, merge 3eb63e7): transport, parts, automation, graph, bakes, midi, devices, project, undo typed (10 areas with clips, about 190 functions; // @return 408 to 238; types.tl 2066 to 1660 lines). TASK-96 #5 and #7 done, #6 (ParamSchema) not. Rest in TASK-594, TASK-595, TASK-596, TASK-597. In review.

2026-12-02: merged part in 2b24fb4 (with review fixes 8ed2e5f). The other 11 areas are TASK-594 to TASK-597; TASK-96 #6 (ParamSchema) is open there.
<!-- SECTION:NOTES:END -->

---
id: TASK-565
title: 'Kinds are listed once: derived tags and names with strum'
status: Done
assignee: []
created_date: '2026-12-01T17:00:00Z'
updated_date: '2026-12-01T19:01:00Z'
labels:
  - agent:builder
  - refactor
milestone: m-22
dependencies: []
priority: medium
ordinal: 833000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Candidate 4 of the review: add strum (owner agreed; the paw-crates.md row is an owner skill edit). Derive tag enums and names from the payload enum: BuiltinKind/Builtin (model/modifiers/builtin.rs:19,:168, the string round trip at :131), Op/Request (paw-plugins/src/sandbox/wire.rs:28,:61,:92; the wire bytes must not change), the as_str/Display/FromStr triads (paw-engine device.rs:52,718-800, backend.rs:67-110, model/custom.rs, paw-types kinds.rs:123). Merge the two Edit enums (sync/compose/props.rs:152, model/props.rs:73) if they are one concept, else rename one. eq::Kind vs dsp::Shape: one if one concept.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 No hand tag enum or string triad left in the listed places
- [ ] #2 Wire format and saved strings unchanged (tests)
- [ ] #3 clippy, nextest, full suite pass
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
2026-12-01: reported: strum derives for BuiltinKind, Op, Quality/Category/DeviceFormat, BackendChoice, ArpMode; MixEdit and BandType renames; net -127 product lines. Review running.

2026-12-01: review: merge (saved strings and wire bytes unchanged; no strum on the audio thread).

On main in merge f1f30bdb24a6a (2026-12-01), set Done by tools/board-sync.sh.

On main in merge f1f30bdb24a6.
<!-- SECTION:NOTES:END -->

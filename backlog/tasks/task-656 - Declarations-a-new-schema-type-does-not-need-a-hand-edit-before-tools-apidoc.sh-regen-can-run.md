---
id: TASK-656
title: >-
  Declarations: a new schema type does not need a hand edit before
  tools/apidoc.sh regen can run
status: Done
assignee: []
created_date: '2026-12-06T09:49:00Z'
updated_date: '2026-12-06T12:04:00Z'
labels:
  - agent:worker
milestone: m-24
dependencies: []
priority: high
ordinal: 924000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found at the merge of TASK-636 after TASK-619. A branch that adds a type to api_schema.json (types.KernelCalls) gets api.d.tl naming it, but the kept declaration runtime/types/paw/types/schema.d.tl does not have it yet. build.rs (crates/paw-core/build.rs:172) then refuses the runtime's Teal, so the paw binary does not build, so tools/apidoc.sh regen (which runs paw) cannot run: a cycle. The orchestrator broke it by copying the record into schema.d.tl by hand; regen then wrote the real file. Fix the cause: for example build.rs and the dev runtime check against declarations made from the current sources when a kept declaration is stale (or schema.d.tl is written by the same step that writes schema.tl), so that adding a schema type works with one regen and no hand edit.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A scratch branch that adds a new type to the schema and uses it in a paw.api signature builds and regenerates with tools/apidoc.sh regen alone, with no hand edit (shown in the report)
- [ ] #2 apidoc check still fails on a stale kept declaration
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
12-06 at the merge of TASK-645: worse than a new schema type. A new Teal module (paw.view) is not in the built binary, and tools/apidoc.sh regen (PAW_RUNTIME=runtime) does not compile Teal, so regen failed until the builder copied code lines into types/schema.d.tl, types/base.d.tl and types.d.tl and added signatures to api.d.tl by hand. The fix must cover a new Teal module, a new schema type and a new paw.api area in one regen.

On main in merge 9a95b6dbed51b (2026-12-06), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

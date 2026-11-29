---
id: TASK-75.3
title: 'Modifier stacks 3: modifier kinds from extensions, run as kernel jobs (M3)'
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
  - TASK-75.2
references:
  - architecture/decisions/0014-generic-modifier.md
  - architecture/decisions/0022-modifier-stack-ux.md
  - architecture/decisions/0025-render-with-provenance.md
  - >-
    architecture/decisions/0057-modifier-kinds-are-a-kind-family-run-by-the-kernel.md
parent_task_id: TASK-75
priority: medium
ordinal: 541000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Bundle M3 of backlog/docs/designs/architecture-plan.md V2.11 (phase 3). Extensions define modifier kinds in Teal through paw.kinds. A kind that is not pure Rust runs as a job in the slot of the turn after the sync (ExternJob, from EL1). An absent kind passes through: the notes play and the entry waits.

This ticket has a title and a description only. The product owner adds the acceptance criteria when its phase starts, from backlog/docs/designs/architecture-plan.md and the ADRs in the references. One Opus agent does the bundle.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 An extension defines a modifier kind in Teal through paw.kinds.define('modifier', name, spec) with a schema; the registry shows it in K and in the MCP kind list
- [ ] #2 A kind that is not pure Rust runs as an ExternJob in the slot of the turn after the sync; the 50 ms limit is for all jobs of one turn and a job that does not fit goes to the next turn with a stale mark
- [ ] #3 An absent kind passes through: the notes play, the entry waits, and the project loses nothing on save (test: open and save a project without the extension)
- [ ] #4 A test with the manual clock shows the job order and the stale mark; no test depends on time
- [ ] #5 paw-extension skill and the extension docs show the new kind; stale-docs search in the report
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

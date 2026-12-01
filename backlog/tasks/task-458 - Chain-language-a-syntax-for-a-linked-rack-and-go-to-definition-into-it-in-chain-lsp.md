---
id: TASK-458
title: >-
  Chain language: a syntax for a linked rack, and go to definition into it in
  chain-lsp
status: Done
assignee: []
created_date: '2026-11-29T23:18:00Z'
updated_date: '2026-12-01T00:40:00Z'
labels:
  - agent:builder
  - follow-up
milestone: m-16
dependencies: []
ordinal: 722000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Criterion 8 of TASK-287 left this: chain-lsp cannot go to the definition of a linked rack, because the chain language has no syntax for a linked rack. Design the syntax (an ADR), build it in chain-syntax, and give chain-lsp go to definition into the rack. A test over stdio with no paw. Milestone m-16.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The chain language has a syntax for a linked rack, with an ADR and a version of the grammar. Evidence: the ADR, and tests of chain-syntax: parse and print give the same text
- [ ] #2 chain-lsp goes to the definition of a linked rack, in the project and in the store layers. Evidence: a test over stdio with no paw that sends textDocument/definition
- [ ] #3 paw writes and reads the linked rack in chain text 2. Evidence: a round trip test of a part with a linked rack
- [ ] #4 The chain language reference page and the how-to for the language server are true. The stale-docs search is in the report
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
2026-11-30: builder started (slot of TASK-460).

2026-12-01: reported; ADR 0101 proposed. In review.

2026-12-01: review: merge (soft items in m-18). Merge queue after TY.

On main in merge ae69365bad83 (2026-12-01), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

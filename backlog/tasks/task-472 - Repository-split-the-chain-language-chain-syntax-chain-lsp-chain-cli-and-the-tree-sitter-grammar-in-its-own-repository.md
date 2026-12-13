---
id: TASK-472
title: >-
  Repository split: the chain language (chain-syntax, chain-lsp, chain-cli and
  the tree-sitter grammar) in its own repository
status: To Do
assignee: []
created_date: '2026-11-30T12:50:00Z'
updated_date: '2026-12-13T13:30:00Z'
labels:
  - agent:builder
  - repo-split
milestone: m-26
dependencies:
  - TASK-312.5
  - TASK-317
  - TASK-471
priority: low
ordinal: 739000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Decision of 2026-11-30 (owner and orchestrator): split a piece out of this repository when it stops changing together with paw; before that, one branch and one merge check prove a change of the API and its users together. The owner makes the new repository and pushes; agents prepare the move on a branch. Criteria: (1) the piece builds and tests in its own tree with no path into this repository (its own flake, CI and test entry point); (2) paw takes it by a tagged version (flake input or crate version) and the full suite passes on it; (3) the git history of the piece is kept (git filter-repo or a subtree split); (4) docs/reference/source-tree.md, the READMEs and the how-to pages point to the new place, and the stale-docs search is in the report; (5) a page says how to change paw and the piece together (a local override of the flake input). Piece: crates/chain-syntax, crates/chain-lsp, crates/chain-cli and tools/tree-sitter-chain. They have no paw dependency by ADR. Start when the syntax has settled: MX-5 (the part graph text), TY (types at ports) and the grammar of the part graph lines have landed, and the crates have gone some weeks with no change that paw drove.
<!-- SECTION:DESCRIPTION:END -->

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
12-13 owner: m-18 split; far work moves to m-26 (Leaves).
<!-- SECTION:NOTES:END -->

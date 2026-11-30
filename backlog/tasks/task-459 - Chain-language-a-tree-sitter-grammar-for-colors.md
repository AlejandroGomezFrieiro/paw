---
id: TASK-459
title: 'Chain language: a tree-sitter grammar for colors'
status: Done
assignee: []
created_date: '2026-11-29T23:18:00Z'
updated_date: '2026-11-30T12:43:00Z'
labels:
  - agent:worker
  - follow-up
milestone: m-16
dependencies: []
ordinal: 723000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Criterion 7 of TASK-287: a tree-sitter grammar of the chain language for colors in editors, with its corpus tests. The build machine needs the tree-sitter CLI (add it to the dev shell). Milestone m-16.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A tree-sitter grammar of the chain language is in the repository, with corpus tests that parse each example of docs/reference/chain-language.md. Evidence: the corpus test run
- [ ] #2 A highlight query gives the colors for nodes, parameters, wires and comments. Evidence: a test of the query on a corpus file
- [ ] #3 The tree-sitter CLI is in the dev shell and the check of the grammar is a tier of nix flake check. Evidence: nix flake check output
- [ ] #4 The README of the grammar says how to use it in an editor. Vale reports 0 alerts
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
2026-11-30: a worker takes it on branch task-459-chain-tree-sitter.

2026-11-30 report: grammar in tools/tree-sitter-chain (39 corpus tests, one per chain block of chain-language.md; 36 highlight assertions; parser generated in the check, not committed); tree-sitter and nodejs in the dev shell; check tree-sitter-chain builds; README with Neovim steps tried in headless Neovim. Merges after TASK-467 and RD-1, with a flake check. MX-5 syntax: TASK-471.

2026-11-30: in merge checks with RD-1, then a flake check.

On main in merge 174e74a4edf (2026-11-30), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

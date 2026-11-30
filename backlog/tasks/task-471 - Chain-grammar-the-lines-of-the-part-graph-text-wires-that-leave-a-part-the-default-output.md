---
id: TASK-471
title: >-
  Chain grammar: the lines of the part graph text (wires that leave a part, the
  default output)
status: Done
assignee: []
created_date: '2026-11-30T11:48:00Z'
updated_date: '2026-11-30T16:59:00Z'
labels:
  - agent:worker
  - follow-up
milestone: m-16
dependencies:
  - TASK-312.5
  - TASK-459
ordinal: 738000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Follow-up of TASK-459 and TASK-312.5 (MX-5). The tree-sitter grammar in tools/tree-sitter-chain covers chain text 1 and 2 as of TASK-459. MX-5 adds the lines of the part graph text: wires that leave the part and its default output. Each needs a rule in grammar.js, a corpus test and a highlight assertion; the check parses the blocks of docs/reference/chain-language.md, so the page's new examples must parse with no ERROR node.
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
2026-11-30: worker started.

On main in merge e53948882fc5 (2026-11-30), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

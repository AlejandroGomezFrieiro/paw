---
id: TASK-469
title: >-
  Chain kinds: the chain text and the folder read the word of a kind from its
  row
status: Done
assignee: []
created_date: '2026-11-30T09:49:00Z'
updated_date: '2026-11-30T11:17:00Z'
labels:
  - agent:worker
  - follow-up
milestone: m-16
dependencies: []
ordinal: 736000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Follow-up of TASK-451. The text field of a BuiltinSplit row is read only by the schema; 'rack' is written by hand in chain_text/print.rs (RACK), chain_text/apply.rs, session/folder/chain_file/read.rs and write.rs. A row whose text is not its word would not parse or print. Read the word from the row in all four places, and make the one-row test also print and parse the new kind in chain text. Also: three local as f32 casts in paw-engine plan/compile.rs with their own expect: use narrow. Optional: compile generic over D: Devices + ?Sized.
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
2026-11-30: a worker takes it on branch task-469-chain-kind-words.

2026-11-30 report: the chain text and the folder read the word from the kind's row (text_of, word_of_text); the one-row test prints and parses a kind whose text differs from its word; compile.rs uses narrow. Render gate identical. Read by me; merge checks run.

On main in merge 898bbf0da65 (2026-11-30), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

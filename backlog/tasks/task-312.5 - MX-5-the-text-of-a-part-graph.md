---
id: TASK-312.5
title: 'MX-5: the text of a part graph'
status: Done
assignee: []
created_date: '2026-11-29T14:08:00Z'
updated_date: '2026-11-30T15:20:00Z'
labels:
  - agent:builder
  - mix
  - bundle
milestone: m-17
dependencies:
  - TASK-312.3
parent_task_id: TASK-312
priority: high
ordinal: 508000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Bundle of TASK-312 (MX). Design: backlog/docs/designs/mix-as-nodes.md, part "The text of a part graph". ADRs 0051 to 0055.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 `:e paw://part/<name>/devices` shows the part graph as chain text 2: the file of the part, then the wires that leave it and its default output.
- [ ] #2 `:w` applies the text as one undo step and says what changed. Each wire goes to the part of its `to` end, and a line equal to the default output is not stored.
- [ ] #3 A text with an error changes nothing. The message gives the line, and the quickfix list has each error.
- [ ] #4 Outside ends resolve by the table of [wires to other parts, and edits by hand](#55-wires-to-other-parts-and-edits-by-hand). A rename writes the new paths at the next save. An end that does not resolve on open stays in the file and `:checkhealth` names it.
- [ ] #5 The language server gets the lanes and the outside ends of the part as its context (`chain_context: 2`), and W302 does not show in the buffer.
- [ ] #6 `devices.chain` saves and loads with the `.state` files beside it. `chain-language.md` tells how paw reads the paths, and a how-to page tells how to route a part by its text.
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
2026-11-30: a builder takes it on branch task-312.5-mx5-graph-text.

2026-11-30 report: :e paw://part/<name>/devices shows the part graph text; :w applies it as one undo step with a message; an error changes nothing (quickfix); unresolved wires stay and :checkhealth names them; chain-lsp gets the context per text. ADR 0084 proposed. Risk named: a send's mute lost on a rewrite of the sends. Opus review runs.

2026-11-30 review: send back. A hand fix of an unresolved line in devices.chain is undone by part.json at the next open; two parts of one name open the first one's text. Soft: a deleted lane line is ignored (now refused with a message, orchestrator decision), undo tests with u, a VCA of a VCA, apply on failure, the loop message. The send mute is not reachable (same on main). The builder fixes it.

2026-11-30 fix report: devices.chain is the only file of unresolved lines; the address takes Name#id; a text without a lane or send wire is refused with how to mute or move; u tests; a VCA over a VCA refused; the project is put back if the apply fails. Full suite 202. Merges with TASK-481; ADR 0084 at the merge.

On main in merge c26fee34ad98 (2026-11-30), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

---
id: TASK-500
title: >-
  Selections as sets: one selection is many ranges or objects in each view
  (Helix and Kakoune), select then act, keep and remove by a query, split by
  bars, design before the API lock
status: Done
assignee: []
created_date: '2026-11-30T16:02:00Z'
updated_date: '2026-11-30T20:22:00Z'
labels:
  - design
  - agent:builder
  - ux
milestone: m-10
dependencies: []
priority: high
ordinal: 768000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The selection today is one visual range per window (docs/reference/grammar.md, visual mode). Helix and Kakoune make a selection a set: many ranges or objects, split, filter by a query (keep/remove), and every operator acts on each. paw can not do this now: the selection is a contract (paw.* selection, operators, dot repeat, registers, the scene) that every view reads, so it must change before the API lock. The curve editor (CE1) already needs a set of points. Design first: the model of a selection (ranges of time x rows, and sets of objects: clips, notes, points, devices), the keys by the key rule (no clash with Vim keys), how operators, registers, dot and macros act on a set, the screens at 80x24 and 120x40, and an ADR. Then the build bundles.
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
2026-11-30: design builder started (slot of G5). Output: a design in backlog/docs/designs/, a proposed ADR, screens, and the build bundles as proposed tickets.

On main in merge a5cc2d8a1cec (2026-11-30), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

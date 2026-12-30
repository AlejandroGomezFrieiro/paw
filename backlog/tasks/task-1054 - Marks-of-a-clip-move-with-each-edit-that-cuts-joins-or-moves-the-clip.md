---
id: TASK-1054
title: Marks of a clip move with each edit that cuts, joins or moves the clip
status: Done
assignee: []
created_date: '2026-12-30T15:10:00Z'
updated_date: '2026-12-30T23:17:00Z'
labels:
  - agent:builder
  - extensions
milestone: m-29
dependencies:
  - TASK-1051
documentation:
  - backlog/docs/designs/professional-notation.md
priority: high
ordinal: 1326000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Bundle 2 of the design of professional notation. ADR 0287: a meta key declares its times and the kernel moves them. Generic: the kernel reads no name of an extension. A command does all of its work or none.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 `S`, `J`, a trim, a stretch, `:m!` and `paw.time.rearrange` keep each mark, also without the extension.
- [ ] #2 A dynamic holds in the right clip of a split.
- [ ] #3 The opera scene, with bars 45 to 62 moved, prints with its keys and dynamics.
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
Gate (owner, 2026-12-30): terminal and keys first. Each feature works in cells with no pictures, by operators, text objects, popovers and Ex, with count, . and u, before the engraved page.

clip.split drops the meta of the clip, so the right half loses marks, bars and tuplets (TASK-1046, 2026-12-30).

tempo.tl of notation (598 lines) keeps the record of the points of each mark. When the kernel moves the times in meta, look at it again: most of it can go. A deleted clip leaves the tempo of its marks (TASK-1051).

From the review of the tempo work: when the kernel moves the times in meta, remove paw.edit.arrange.left_words and its uses in ex.tl and sections/arrange.lua, the last bullets of ex.md (When a clip is cut) and limits.md, and LEFT in tests/ripple.lua. When a clip with tempo marks is deleted, or cut so that a mark is on no page, the points in wrote of its marks stay in the map: take them away if they are still as written.

From the import and export work (2026-12-30): after a split, a tuplet over more than one beat can be lost in the right half.

Review 1: HOLD. The kernel rule is good. The full score after a cut draws a span two times, loses the signs of a piece of rests and leaves bars blank after a meter change. A tempo edit between S and J gives two rit. marks. Sent back.

On main in merge ca2e4b71ed9e68 (2026-12-31), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

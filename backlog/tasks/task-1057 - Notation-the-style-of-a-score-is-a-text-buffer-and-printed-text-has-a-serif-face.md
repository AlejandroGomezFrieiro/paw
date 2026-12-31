---
id: TASK-1057
title: >-
  Notation: the style of a score is a text buffer, and printed text has a serif
  face
status: Done
assignee: []
created_date: '2026-12-30T15:10:00Z'
updated_date: '2026-12-31T01:52:00Z'
labels:
  - agent:builder
  - extensions
milestone: m-29
dependencies:
  - TASK-1048
documentation:
  - backlog/docs/designs/professional-notation.md
priority: high
ordinal: 1329000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Bundle 5 of the design of professional notation. ADR 0291. PaintOp::Text gets a face and italic: the paused window must learn them later. A command does all of its work or none.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 No staff is cut at 30 parts on A4.
- [ ] #2 A key in the buffer changes the page and undoes.
- [ ] #3 Parts keep their own size.
- [ ] #4 Title and composer have commands.
- [ ] #5 Stage directions are italic, and page text is serif.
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

Why this comes early (design part 7): the opera score on A4 at 7 mm has 22 of 30 pages with a system that is too tall. The terminal must also say the staff size: today only the window and the export say it.

Review 1: HOLD for small things; pages and spacing are near MuseScore. Sent back: a style file with # in a part name, messages that give the real staff size and pages, letters that the font does not have (Japanese lyrics draw nothing).

On main in merge 5df6e889745462 (2026-12-31), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

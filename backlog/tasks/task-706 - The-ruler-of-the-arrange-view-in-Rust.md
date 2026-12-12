---
id: TASK-706
title: The ruler of the arrange view in Rust
status: Done
assignee: []
created_date: '2026-12-07T15:55:00Z'
updated_date: '2026-12-12T14:42:00Z'
labels:
  - agent:builder
milestone: m-23
dependencies: []
ordinal: 974000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the plan of the row map (ADR 0151, proposed): the ruler (paw.ruler, which the sections extension extends) stays a kept surface of Lua, so a scroll or a zoom calls Lua once. Port the ruler rows to the painter, with an extension point for sections.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A scroll or a zoom of the arrange view calls Lua 0 times with the default ruler and with sections
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [x] #1 Each acceptance criterion is met, and the notes give its evidence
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
12-10 part 1 merged: the kernel composes the ruler (api/ruler.rs), bars and beats rows in Rust, the Lua compositor and its flag gone, parity rows are goldens. x -13% (ruler bucket 10.8M to 2M). ADR 0161 accepted (amends 0041, 0044). Left (AC #1, part 2): the kept ask of each window, providers declare sight (default true), a valid range of marks, folds in cells, the drop list; then a scroll or zoom calls Lua 0 times.

12-10: part 2 started and stopped at once (owner: weekly budget freeze). Branch task-706-p2 has no commits of value; start part 2 fresh from main.

12-12: part 2 restarted fresh from main on branch task-706-ruler-p2 (owner: finish m-23 first). One builder, one report.

12-12: part 2 reported at 046d4d6c: zl zh zi zo call Lua 0 times (default ruler and sections), zl -60%, zi -67%. Proposed ADR 0162 amends ADR 0161 part 2. In review.

12-12: part 2 merged (046d4d6c, 9517c22d, 81373d9c; main 6f22295). zl -60%, zi -67%, 0 Lua calls with the default ruler and sections. Review: one hard finding (K axis) fixed with a mutation. ADR 0162 accepted (amends 0161 part 2). Not built: the paw.reads watch, the kernel tempo row.
<!-- SECTION:NOTES:END -->

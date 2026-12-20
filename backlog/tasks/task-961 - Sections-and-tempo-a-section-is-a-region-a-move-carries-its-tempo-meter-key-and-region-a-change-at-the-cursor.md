---
id: TASK-961
title: >-
  Sections and tempo: a section is a region, a move carries its tempo, meter,
  key and region, a change at the cursor
status: Done
assignee: []
created_date: '2026-12-20T11:31:00Z'
updated_date: '2026-12-20T16:33:00Z'
labels:
  - agent:builder
  - sections
  - tempo
milestone: m-25
dependencies: []
priority: high
ordinal: 1233000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Build of ADRs 0236 and 0237. Design: backlog/docs/designs/sections-tempo-utau.md part 5, steps 1 to 4 and 6 to 9 (the rearrange rules and the Held trait in the model with the property; Session::rearrange, paw.time.rearrange, the event and the words; the sections extension on regions with the converter of meta.sections; the section edits through the rearrange; interop writers read regions only; the message of :region.move; paw.tempo.change_at, :tempo.move, :tempo.remove, :timesig.remove; core :key, :key.remove, :key.move) and the pages of step 22 for these. Step 5 (the register of a section) is a later wave. Written chords (ADR 0240) do not exist yet: give Held a place for them.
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
On main in merge d8e55c6e969c4c (2026-12-20), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

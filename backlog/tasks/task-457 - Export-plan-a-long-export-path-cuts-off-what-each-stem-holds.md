---
id: TASK-457
title: 'Export plan: a long export path cuts off what each stem holds'
status: Done
assignee: []
created_date: '2026-11-29T20:38:00Z'
updated_date: '2026-11-30T05:57:00Z'
labels:
  - ux
  - bug
  - agent:worker
milestone: m-15
dependencies: []
priority: low
ordinal: 721000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The plan float of :export stems is at most 120 columns wide, and its first column is the full path of each file. With a long export folder, the column that says what each stem holds is cut off (found 2026-11-29: a test read the screen and failed under a long TMPDIR). Show each path relative to the export folder, or wrap the row, so the holds column always shows.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 With an export folder of 100 characters, the plan shows what each stem holds, with a real-key test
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
2026-11-30: a worker fixes TASK-461 and TASK-457 on branch task-461-gif-rig-and-export-plan.

2026-11-30 report: fixed on branch task-461-gif-rig-and-export-plan (461: the rig shows a stills-only scene before its first shot, tui-parts-score.png remade; 457: the plan cuts the file path from its start, golden test with a 100-character folder). Orchestrator read the diff; merged in the scratch tree, merge checks run.

2026-11-30 merged with TASK-461 (b852d52a72); merge checks passed.
<!-- SECTION:NOTES:END -->

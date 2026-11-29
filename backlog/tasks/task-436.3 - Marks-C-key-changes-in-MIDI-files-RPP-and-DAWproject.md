---
id: TASK-436.3
title: 'Marks C: key changes in MIDI files, RPP and DAWproject'
status: Done
assignee: []
created_date: '2026-11-29T15:32:00Z'
updated_date: '2026-11-29T19:21:00Z'
labels:
  - agent:worker
  - marks
milestone: m-10
dependencies:
  - TASK-436.1
parent_task_id: TASK-436
priority: high
ordinal: 526000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Bundle of TASK-436. Design: backlog/docs/designs/marks.md, part "6.3 Ticket C". ADR 0058. Owner answers 2026-11-29: ma is one undo step; 'a keeps the part and `a goes to it; ]' [' stop at marks only; m Enter names the mark at the cursor; a new sync mark holds its seconds.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The import of a MIDI file reads each key signature (meta event `FF 59`) as a key change, and the export writes each key change as one. A test of `paw.midifile` proves both.
- [ ] #2 The import and the export of RPP and DAWproject keep the key changes where the format has them, and the README of `interop` says which format keeps what.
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
2026-11-29: an agent builds this on branch task-436.3-*.

2026-11-29: the worker reports both criteria met (commit a4435502): MIDI FF 59 key signatures import and export with a round-trip test; RPP and DAWproject have no key change field, and the interop README says so. In review.

2026-11-29 review: sent back. The export folds sharps into -5..6, so 6 and 7 sharps or flats change on a round trip (Gb major exports as F# major). Fix with the name tables and a round-trip test of -7..7 in both modes; also assert that an import is one undo step.

2026-11-29: the fix is in (e1943797): names go back to their own signature through the tables of key_name_of; a round-trip test of -7..7 in both modes; the import is one undo step, asserted. The orchestrator checked the fix; merge checks run.

On main in merge ba18e4b5 (2026-11-29), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

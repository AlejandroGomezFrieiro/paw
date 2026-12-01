---
id: TASK-554
title: Readback, watch, clip_jobs and freezing keep their groups in modules of state
status: Done
assignee: []
created_date: '2026-12-01T14:20:00Z'
updated_date: '2026-12-01T19:52:00Z'
labels:
  - agent:builder
  - refactor
milestone: m-21
dependencies:
  - TASK-547
priority: medium
ordinal: 822000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Follow-up of TASK-547 (ADR 0117 proposed): do the same split as files_watch and recording for the session groups readback, watch, clip_jobs and freezing, then midi_in and audition; each module goes into tools/ast-grep/rules/session-module-state.yml. The design table of TASK-547 (its report) gives readers and writers. Also split AudioCache so that stretching and media own their part (touches the sync and the engine mirror).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Each listed group is a module of state with private fields and a small interface; the glue stays in the parent file
- [ ] #2 The ast-grep rule covers each new module
- [ ] #3 AudioCache is split, or the report says why it stays
- [ ] #4 No behaviour change: render-gate bit-identical, full suite and paw-core nextest pass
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
From the TASK-547 review: Recorder has ~6 thin accessors (take_number, closing, offset/set_offset, is_recording, failed, dropped) and the glue still builds clips from Take accessors; deepen them if a use site allows.

2026-12-01: done on branch task-554-session-groups (2af14ae..fe3d4ec): six groups are modules of state with private fields; AudioCache stays one group (one call from the sync, one eviction step). Review running.

2026-12-01: review: merge. The double-cancel note of the report is wrong (pure refactor). Follow-up for the limit test made.

On main in merge e8be6a51475df (2026-12-01), set Done by tools/board-sync.sh.

On main in merge e8be6a5.
<!-- SECTION:NOTES:END -->

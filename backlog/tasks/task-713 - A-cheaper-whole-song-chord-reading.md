---
id: TASK-713
title: A cheaper whole-song chord reading
status: Done
assignee: []
created_date: '2026-12-08T07:48:00Z'
updated_date: '2026-12-08T12:29:00Z'
labels:
  - agent:builder
milestone: m-23
dependencies: []
ordinal: 981000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the chord update work: one reading of the whole song costs about 90 M instructions on the large bench project, and an edit of every note (:%quantize, u) pays it. The update already runs in a slice job after the key. Make the whole reading cheaper: a reading by slices (ADR 0127 R4), or path_of and key_path made incremental. Design first.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A whole-song reading of the large bench project costs at most 30 M instructions, or runs in slices of at most the slice budget
- [ ] #2 The chord reading stays the same: the harmony tests pass unchanged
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
12-08: one sweep reads the whole song, with a radix sort by grid step. SongReading::whole 92.7 -> 27.5 M; api:harmony_revision of :%quantize 1/4 92.3 -> 45.1 M, of u 109.0 -> 47.8 M (3 runs, spread under 0.6%). The reading is the same to the last bit (parity with the old reader). In review.

On main in merge 5d418cbe26965 (2026-12-08), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

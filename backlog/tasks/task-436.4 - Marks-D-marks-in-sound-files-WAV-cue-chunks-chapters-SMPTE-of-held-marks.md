---
id: TASK-436.4
title: 'Marks D: marks in sound files (WAV cue chunks, chapters, SMPTE of held marks)'
status: Done
assignee: []
created_date: '2026-11-29T15:32:00Z'
updated_date: '2026-12-02T14:36:00Z'
labels:
  - agent:builder
  - marks
  - media
milestone: m-18
dependencies:
  - TASK-436.2
parent_task_id: TASK-436
priority: high
ordinal: 527000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Bundle of TASK-436. Design: backlog/docs/designs/marks.md, part "6.4 Ticket D". ADR 0058. Owner answers 2026-11-29: ma is one undo step; 'a keeps the part and `a goes to it; ]' [' stop at marks only; m Enter names the mark at the cursor; a new sync mark holds its seconds.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The export of a WAV file writes a `cue ` chunk with a `labl` and a `note` for each mark, and an `ltxt` for each region, when the words of the export ask for it.
- [ ] #2 The import of a sound file with cue points puts a mark of `kind=cue` at each point, at the place of the clip.
- [ ] #3 The export of MP3, Ogg, Opus and FLAC writes the marks of `kind=chapter` as chapters of the format.
- [ ] #4 A frame rate of the project (an optional new field) shows the time of a held mark in SMPTE in `K`, `:marks` and `paw://marks`.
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
Owner 2026-12-02: WAV cue points stay opt-in (marks=true); no drop-frame timecode until a user asks for broadcast timecode.

On main in merge d8a42f830f71f (2026-12-02), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

---
id: TASK-761
title: Write safety copies in the background and keep three good generations
status: Done
assignee: []
created_date: '2026-12-11T21:28:00Z'
updated_date: '2026-12-13T19:19:00Z'
labels:
  - agent:builder
  - terminal-first
  - safety
milestone: m-25
dependencies:
  - TASK-759
references:
  - runtime/lua/paw/autosave.lua
  - crates/paw-core/src/session/project.rs
  - tests/safety.lua
priority: high
ordinal: 500
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Capture a consistent edit revision with plugin state and the active take. Measure capture separately. Move encoding and file work out of the key turn. Replace whole file pattern matching with typed recovery metadata.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Block the writer in a test. Keys still work. Bound the queue and coalesce edits without losing the start of a take. A late completion cannot overwrite a later save or another project.
- [ ] #2 Publish atomically. Keep the last three valid copies per session and protect any open recovery source. A full disk or corrupt newest file leaves the previous copy usable and reports the error.
- [ ] #3 List copies without reading each project body. Test quoted names, concurrent sessions, legacy JSON, autosave turned off and shutdown during a write.
- [ ] #4 Compare key latency during copies to the baseline. Meet p95 under 16 ms for navigation and 50 ms for edits with no new xruns. Report slow plugin capture separately.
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
From 759 (12-13): generation files <file>.<n>.json also end in .json, so the list must group them by session. Never remove the open recovery source (paw.autosave.source()). paw.api.project_backup_note reads only the note.

PO 12-13: dropped the dependency on TASK-760. The owner puts safety first, and AC 4 here takes its own key latency baseline (before and after the change, same song, same keys). TASK-760 stays a separate bench ticket and may reuse this baseline.

12-13 fix round: afe35d6 (S1: the folder fsync runs after the mutex is released), d456653 (S3: paw.api.project_backup_failing; the timer tries again at each tick while copies fail; test 'a safety copy that failed is written once the disk takes it, with no new edit' + mutation; S4 doc lines). One gate run before the merge of main failed with no kept FAIL line; three runs after passed. Merge check running.

12-13: merged (review MERGE, fix round S1/S3/S4, merge check all passed). ADR 0169 accepted (amends 0166).
<!-- SECTION:NOTES:END -->

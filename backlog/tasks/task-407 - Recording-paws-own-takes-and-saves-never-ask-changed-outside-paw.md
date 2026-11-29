---
id: TASK-407
title: 'Recording: paw''s own takes and saves never ask ''changed outside paw'''
status: Done
assignee: []
created_date: '2026-11-29T07:34:00Z'
updated_date: '2026-11-29T10:34:00Z'
labels:
  - agent:builder
  - bug
  - ux
milestone: m-15
dependencies: []
priority: high
ordinal: 476000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Owner 2026-11-29: in a recording session, each Esc or <leader>space brings many y/n questions that files changed on disk. paw must take care of it: no question for files that paw wrote itself.

Found cause (orchestrator): crates/paw-core/src/session/files_watch.rs counts every file under media/ (counts()), and only writes noted by FileWatch::wrote() are known as paw's own. The take writer threads (session/recording.rs, Take) write the WAV of a take into media/ and adopt_recordings() hard-links scratch recordings into media/ on save; neither notes the write. Also check the peaks/derived files, freeze and render outputs, and the save after a take. The question is asked from runtime/lua/paw/external.tl (opt.on_external_change).

Design to decide in the ticket: a file that paw writes over a long time (a take) is known as paw's own while it is written and at its end (its final hash), so a settle in the middle of a take does not report it. A real outside change during recording (transport running or a take writing) is held and asked only when the transport stops, never in the middle of a take.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A recording of audio and of MIDI, with loops and punch, then save, gives no 'changed outside paw' question (test with real keys)
- [ ] #2 A file changed outside paw while a take records is asked about only after the transport stops, once
- [ ] #3 Every writer of paw into the project folder (takes, adopt on save, media collect, freeze/render, derived media) notes its write; a Rust test per writer kind
- [ ] #4 Docs that tell about on_external_change are true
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
On main in merge 2b3e67d8 (2026-11-29), set Done by tools/board-sync.sh.

Merged 2b3e67d8 + 5fc68f22 (Store::root test-only) after four review rounds. Cause: the take writers and other writers wrote into the project folder with no claim. Fix: OwnWrites/OwnFile claims for every writer in paw-core, fs_api::Files and paw.api.fs_write / paw.util.write_file for the runtime, a hold during the transport, watches that follow new, removed and moved folders, media_new_path with name checks and a bounded reservation. Two lints keep the class closed: tools/ast-grep/writes (rustlint.sh) and tools/writelint.lua, each with an allow-list with reasons. Merge checks: full suite 187/187, nextest 814, clippy clean after the fix. Follow-ups: TASK-418, TASK-419.
<!-- SECTION:NOTES:END -->

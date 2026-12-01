---
id: TASK-546
title: >-
  A saved field is written once: no record mirror where the file equals the
  model, no old-file readers
status: Done
assignee: []
created_date: '2026-12-01T11:06:00Z'
updated_date: '2026-12-01T19:01:00Z'
labels:
  - agent:builder
  - architecture
milestone: m-21
dependencies: []
priority: high
ordinal: 814000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
A new field of a part or lane touches Part (crates/paw-core/src/model.rs:215, serde try_from PartRecord), model/record.rs (446 lines, a mirror of the saved shape), session/folder/ (4860 lines), sync/*.rs, api/*.rs and the generated API files; 'mute' is in 16 files, and the stack panel commit touched about 27 files. The record mirror also holds readers of old files (OldArm and others, 6 files), which ADR 0008 (no compatibility before a tagged release) says need not exist. Save the model types as they are where the file shape equals the memory shape, keep a record only where they really differ, delete the old-file readers, and let sync learn what changed from one change-list interface of the project so that a plain new field needs no sync code.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Each old-file reader is deleted (ADR 0008); the test files and render-gate folders that held old shapes are updated
- [ ] #2 Each record type that only mirrors its model type is gone; each one that stays has a doc comment that says why the file differs
- [ ] #3 Sync reads changes through one interface; adding a plain saved field to a part needs the model, its test and nothing in sync/
- [ ] #4 The folder round-trip test covers every saved field of parts and lanes without a test per field
- [ ] #5 Render-gate stays bit-identical except for the documented shape changes; a proposed ADR records the change; architecture/08-concepts.md changes are listed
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
2026-12-01: started.

2026-12-01: reported. Old-file readers deleted (ADR 0008); records stay where the file differs; Part::changed_fields is the one change list (sync and undo history read it); full-field fixture with 3 tests; per-edit change list designed as a target in ADR 0116. Owner action before merge: open and save each own project once with the paw of main. Review running.

2026-12-01: review: send back. Old-format files open with silent data loss or a bare io error (no deny_unknown_fields); stale docs on old formats.

2026-12-01: fix 3aa83bf: a file of an older paw is refused with one line (file, older paw, what to do); docs fixed; 214/214 suite, paw-core 703. Ready; held until the owner has saved own projects with main's paw.

2026-12-01: owner saved own projects; merge queued after 549.

On main in merge 878d909742e1e (2026-12-01), set Done by tools/board-sync.sh.

On main in merge 878d909742e1.
<!-- SECTION:NOTES:END -->

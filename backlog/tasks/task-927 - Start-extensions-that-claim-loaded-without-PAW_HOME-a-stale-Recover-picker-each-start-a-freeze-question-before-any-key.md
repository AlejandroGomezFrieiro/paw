---
id: TASK-927
title: >-
  Start: extensions that claim loaded without PAW_HOME, a stale Recover picker
  each start, a freeze question before any key
status: Done
assignee: []
created_date: '2026-12-18T21:36:00Z'
updated_date: '2026-12-19T10:07:00Z'
labels:
  - agent:builder
  - startup
  - bug
milestone: m-25
dependencies: []
priority: high
ordinal: 1199000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Second evaluation, session 16. (1) A binary outside the source tree with no PAW_HOME: :extensions lists all twelve as loaded at start, but their commands do not exist (:utau.status: no command), parts say UTAU voice is not installed, paw.ext.bundled_dir() is nil. The start message ends 'and 1 more warnings, in the log' and the log has no more warnings. Say once and clearly that the bundled extensions were not found and how to fix it; :extensions must not say loaded. (2) A config path to the utau engine that no longer exists gave no message. (3) Every start shows the same Recover picker for an unsaved project older than the last save; after Esc the picker stays drawn until another float covers it (Ctrl-l does not clear it). A recovery copy older than the saved project is not offered, and Esc clears the float. (4) At start, before any key: 'Str Pad is frozen: unfreeze it to hear this edit? (y/n)'. No question without an edit.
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
On main in merge 550dd9490e8413 (2026-12-19), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

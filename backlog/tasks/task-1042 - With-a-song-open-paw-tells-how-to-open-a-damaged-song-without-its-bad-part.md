---
id: TASK-1042
title: With a song open, paw tells how to open a damaged song without its bad part
status: To Do
assignee: []
created_date: '2026-12-25T04:35:00Z'
labels:
  - agent:worker
milestone: m-18
dependencies: []
priority: medium
ordinal: 1314000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found while a report of a refused save was examined (2026-12-25). When :e of a song fails because a part file is damaged, docs/how-to/recover-lost-work.md and docs/reference/project-files.md say that Enter opens the rest of the project. That is true only when the open project has no parts (runtime/lua/paw/defaults/keys.tl:1086). With a song open, Enter is the key that edits a clip, the old song stays open, and a :w then goes to the old song. :recover 1 works in both cases. So a user can think that the damaged song is open when it is not.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 With a song open, the message of the failed :e says that the old song is still open, and names a command that opens the damaged one
- [ ] #2 Both pages are true for both cases
- [ ] #3 A test with real keys does the whole way with a song open: the failed :e, the command of the message, :w, and the files of the damaged part keep their bytes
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

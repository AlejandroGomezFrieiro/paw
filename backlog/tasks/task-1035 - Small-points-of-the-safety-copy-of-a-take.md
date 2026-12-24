---
id: TASK-1035
title: Small points of the safety copy of a take
status: To Do
assignee: []
created_date: '2026-12-24T19:57:00Z'
labels:
  - agent:worker
milestone: m-18
dependencies: []
priority: low
ordinal: 1307000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the second review of the safety copy of takes (2026-12-24), none loses a take. (1) The copy at the start of a sound take reads no plugin state when nothing changed; a plugin that changes and does not tell it has its old state there. Main read it. (2) By reading: drop_overrides removes an override with no edit, so a copy that is due only for a take can have an older value of a parameter. (3) A copy of an older paw, of a project that was never saved: after :w with no import of the take, the copy goes and only the message had the path of the file. (4) A copy just after a seek can warn that the file of the new take does not exist. (5) recording.md says that paw makes no copies with autosave = 0, but a panic writes one; project-files.md says that paw makes a new copy at once after a save, not true with autosave = 0.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Points 1 and 2 are shown or refuted by a test with the fake plugin
- [ ] #2 The pages are true with autosave = 0
- [ ] #3 No warning names a file of a take that has recorded nothing yet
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

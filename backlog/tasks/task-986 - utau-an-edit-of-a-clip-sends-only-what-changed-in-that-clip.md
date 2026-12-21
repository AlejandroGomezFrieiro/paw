---
id: TASK-986
title: 'utau: an edit of a clip sends only what changed in that clip'
status: To Do
assignee: []
created_date: '2026-12-21T22:07:00Z'
labels:
  - agent:builder
  - utau
milestone: m-28
dependencies:
  - TASK-984
  - TASK-981
priority: high
ordinal: 1258000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Step 4. Build the design of TASK-984 after the owner accepts it: no snapshot of the whole song for an edit, stable note ids, and a tempo change that sings again only the phrases whose sound it changes.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 An edit of one note reads one clip and sends the notes that changed: a test counts the reads and the notes sent on a song with many vocal parts
- [ ] #2 A tempo change after a phrase does not sing the phrase again
- [ ] #3 The time of a key is under the limit of AGENTS.md on a large song, by a count of work and not by a clock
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

---
id: TASK-538
title: A clip change event when an extension's modifier result arrives
status: To Do
assignee: []
created_date: '2026-12-01T09:09:00Z'
labels:
  - agent:worker
milestone: m-18
dependencies: []
priority: low
ordinal: 806000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From M5 review (2026-12-01): when the result of an extension modifier kind arrives after a turn (Results::finish makes clips ready), no clip event fires, so chord names and language-server documents stay stale until the next edit of the clip. Send a clip change for each clip that becomes ready.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A clip whose extension result arrives fires one clip change; chord names and the server document then read the new result
- [ ] #2 A test with a stand-in extension kind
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

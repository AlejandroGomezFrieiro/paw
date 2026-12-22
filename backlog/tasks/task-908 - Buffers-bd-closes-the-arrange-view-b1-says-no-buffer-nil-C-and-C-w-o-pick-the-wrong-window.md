---
id: TASK-908
title: >-
  Buffers: :bd closes the arrange view, :b1 says no buffer nil, <C-^> and <C-w>o
  pick the wrong window
status: Done
assignee: []
created_date: '2026-12-18T14:16:00Z'
updated_date: '2026-12-22T07:24:00Z'
labels:
  - agent:worker
  - buffers
  - bug
milestone: m-25
dependencies: []
priority: medium
ordinal: 1180000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found by the user evaluation of 2026-12-18 (a 51-part song). :bd on a text buffer opened from the arrange view closed the arrange view too and left an empty Start window. :b1 said 'no buffer nil'. <C-^> went to another text buffer. <C-w>o kept an old piano roll.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Tests with real keys: :bd on a text buffer returns to the arrange view; :b1 goes to buffer 1 or says it does not exist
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
Partly merged 2026-12-18; the rest was not reproduced (see the bundle report). The second evaluation decides.

2026-12-22: fixed. tests/windows.lua 'on a text buffer shows again what the window showed, and :b1 shows buffer 1' guards it; <C-^> and <C-w>o replayed with real keys on the newest build.
<!-- SECTION:NOTES:END -->

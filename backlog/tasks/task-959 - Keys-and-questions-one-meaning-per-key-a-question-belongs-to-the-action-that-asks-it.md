---
id: TASK-959
title: >-
  Keys and questions: one meaning per key, a question belongs to the action that
  asks it
status: Done
assignee: []
created_date: '2026-12-20T11:31:00Z'
updated_date: '2026-12-20T16:33:00Z'
labels:
  - agent:builder
  - ui
  - keys
milestone: m-25
dependencies: []
priority: high
ordinal: 1231000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Build of ADR 0235. Design: backlog/docs/designs/feedback-and-keys.md part 5, steps 7 (Q1: the column user, the freeze question only for a user's change), 9 (K4: f in the inspector searches every device of the part, /d2 in the roll finds the row D2), 13 (K2, K3: + - <C-a> <C-x> on a clip act on the clip, ic is the clip in every view, the chord moves to ih and the drum hit to in; every page and tutor lesson that names them) and 14 (the small items, one commit each). Also TASK-957 (plans by a dry run that name every removal; the gc and curve messages). Step 8 (paw.ui.ask) goes with the note-entry bundle.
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
On main in merge 48053b5a9e6879 (2026-12-20), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

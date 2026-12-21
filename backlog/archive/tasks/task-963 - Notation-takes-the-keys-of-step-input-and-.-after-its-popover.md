---
id: TASK-963
title: Notation takes the keys of step input and . after its popover
status: To Do
assignee: []
created_date: '2026-12-20T12:43:00Z'
updated_date: '2026-12-21T03:28:00Z'
labels:
  - agent:worker
  - notation
  - keys
milestone: m-25
dependencies: []
priority: medium
ordinal: 1235000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Rest of step 5 of backlog/docs/designs/note-entry.md (ADRs 0239, 0241), not done in the step-input bundle: the notation extension gets the Q1 keys (= note values that stay, digits as counts) and paw.keymap.repeat_line in its popover; about 36 places in its tests, its doc/reference.md and its key bar. Also the other keys with repeatable = false that change the project (ADR 0241 point 2), and a new tui-pianoroll GIF.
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
Built in TASK-970 (was in 964, not started there).

Moved into TASK-970 item 2 (notation step keys, repeat_line, the repeatable=false audit, the GIF). TASK-964 did not do it. Archived as a duplicate; TASK-970 holds the work.
<!-- SECTION:NOTES:END -->

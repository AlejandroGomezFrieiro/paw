---
id: TASK-940
title: >-
  A pager takes typed keys: ':' after a pager runs letters as keys of the
  arrange view
status: Done
assignee: []
created_date: '2026-12-18T23:09:00Z'
updated_date: '2026-12-19T10:08:00Z'
labels:
  - agent:worker
  - windows
  - bug
milestone: m-25
dependencies: []
priority: high
ordinal: 1212000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Second evaluation, review-2 section 4 problem 5: :w x.rpp opens the 'Not written to …' pager; then ':export y.mid' Enter: the ':' does not open a command line and the letters run as normal keys: undo steps 'Add a part below (keys o)', 'Arm for recording (keys r)', … A pager or float takes ':' (closes and opens the command line), and never passes typed text to the view below. Real-key test.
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
On main in merge b7bbe4e2afdea3 (2026-12-19), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

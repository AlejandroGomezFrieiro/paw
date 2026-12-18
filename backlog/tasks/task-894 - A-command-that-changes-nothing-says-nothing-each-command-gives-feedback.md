---
id: TASK-894
title: 'A command that changes nothing says nothing: each command gives feedback'
status: Done
assignee: []
created_date: '2026-12-18T13:03:00Z'
updated_date: '2026-12-18T19:34:00Z'
labels:
  - agent:worker
  - bug
  - feedback
milestone: m-25
dependencies: []
priority: medium
ordinal: 1166000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found in a user evaluation of 2026-12-18: an agent made a 51-part song with real plugins as a musician. ':t27 105,120transpose -24' on a range with no notes printed nothing at all, and the user waited for a message. The rule of paw: each action says what it did. Find the commands of the range grammar that print nothing when they change nothing, and give each a message (for example 'no notes in bars 105-120 of Lead').
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A list in the notes of each command checked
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
Evaluation items: musicops gzpp/gztt print nothing; transpose on bars with no notes prints nothing.

Merged 2026-12-18 with the evaluation fixes (owner: merge without the flake check to start the second evaluation).
<!-- SECTION:NOTES:END -->

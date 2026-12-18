---
id: TASK-891
title: >-
  A new part joins or leaves a group by accident: o under the last member, and a
  part from a template
status: Done
assignee: []
created_date: '2026-12-18T13:03:00Z'
updated_date: '2026-12-18T19:35:00Z'
labels:
  - agent:worker
  - bug
milestone: m-25
dependencies: []
priority: medium
ordinal: 1163000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found in a user evaluation of 2026-12-18: an agent made a 51-part song with real plugins as a musician. (1) o on the last part of the Drum Bus group made the new part a member of the group (the user expected a new line below, outside, as o after a fold in Vim). (2) A part made from a part template (\Ti) between members of a group sits among them but is not in the group (no group line, paw://parts shows no 'in'). One rule for both: a new part goes in a group only when the user asks, and the screen shows the truth.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The rule is written in the reference of groups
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
Merged 2026-12-18 with the evaluation fixes (owner: merge without the flake check to start the second evaluation).
<!-- SECTION:NOTES:END -->

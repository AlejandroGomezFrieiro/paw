---
id: TASK-528
title: >-
  Lane strips: inserts, another output, and a MIDI lane with its instrument on
  its own strip
status: To Do
assignee: []
created_date: '2026-11-30T23:24:00Z'
updated_date: '2026-12-01T06:20:00Z'
labels:
  - agent:builder
  - follow-up
milestone: m-18
dependencies: []
priority: low
ordinal: 796000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Follow-up of TASK-470 (ADR 0104). A lane strip has no inserts today, always plays into its part's head, and only audio lanes take one.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The mixer column of a lane strip has keys and hit regions, and a visual selection over lane strip columns acts on them (TASK-470 report)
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
2026-12-01 PO: the mixer column of a lane strip (keys, hit regions, visual selection) added from the TASK-470 report.
<!-- SECTION:NOTES:END -->

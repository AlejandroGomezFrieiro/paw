---
id: TASK-569
title: Events to Lua by concern, with one scoped change event
status: To Do
assignee: []
created_date: '2026-12-01T17:00:00Z'
updated_date: '2026-12-06T09:15:00Z'
labels:
  - agent:builder
  - architecture
milestone: m-18
dependencies: []
priority: low
ordinal: 837000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Candidate 8 of the review, for the API lock: KernelEvent (paw-core/src/events.rs:320, 49 variants; 3 empty ones mean draw again) grouped by concern, with one scoped changed event; the Teal declaration and docs/reference/events.md come from the enum (with TASK-556).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 ADR proposed; extensions and views move in the same work
- [ ] #2 events.md and the Teal declaration of the events come from the enum, and git does not keep events.md (or the report says why it stays)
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
2026-12-01 PO: merged TASK-556 into this ticket (same work: events.md as a product of the generator). TASK-556 is archived.

12-06 triage: see TASK-637 (D1a): events reach Lua only with a listener; the scoped change event is designed there.
<!-- SECTION:NOTES:END -->

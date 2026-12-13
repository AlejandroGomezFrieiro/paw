---
id: TASK-757
title: Keep the take if the recording writer fails
status: Done
assignee: []
created_date: '2026-12-11T21:27:00Z'
updated_date: '2026-12-13T10:46:00Z'
labels:
  - agent:builder
  - terminal-first
  - safety
milestone: m-25
dependencies: []
references:
  - crates/paw-core/src/session/recording.rs
  - crates/paw-engine/src/record.rs
  - tests/safety.lua
priority: high
ordinal: 100
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
A failed writer join currently becomes zero frames. Treat an unknown length differently from an empty file. Preserve the original bytes for recovery.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Force the writer to fail after a known signal. Stop the take and verify that the file still exists and the valid prefix can be recovered without modifying the original.
- [ ] #2 Name the part, file and recovery action. Other writers finish and their clips play. No false success message.
- [ ] #3 Cover a truly empty take, a short write and a failed final header. Never delete on an unknown result.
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
12-13: built on task-757-take-safety (0e69015f); in review.

12-13: merged at 8b846e7ce7bd4b (review MERGE, merge check all passed, ADR 0167 accepted).
<!-- SECTION:NOTES:END -->

---
id: TASK-779
title: A take whose writer panics keeps the gap marks of what it wrote
status: Done
assignee: []
created_date: '2026-12-13T10:25:00Z'
updated_date: '2026-12-14T01:09:00Z'
labels:
  - agent:worker
  - recording
milestone: m-25
dependencies: []
priority: low
ordinal: 1034000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the review of the take safety work (12-13). A writer that panics gives Written::lost with empty gaps, so the recovered clip plays with no lost marks even when the take had gaps. Keep the gaps that the writer saw before the panic (crates/paw-engine/src/record.rs, crates/paw-core/src/session/recording.rs).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A Rust test: a take with a gap whose writer then panics gives the recovered clip the gap marks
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
12-13 owner: moved into m-25 by the stability audit.

Do together with TASK-780 in one worker branch.

12-14: merged (review OK; merge check all passed).
<!-- SECTION:NOTES:END -->

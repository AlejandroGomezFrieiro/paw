---
id: TASK-550
title: Plugin loads run as jobs of the session
status: Done
assignee: []
created_date: '2026-12-01T11:46:00Z'
updated_date: '2026-12-01T18:46:00Z'
labels:
  - agent:builder
  - refactor
milestone: m-21
dependencies:
  - TASK-544
priority: medium
ordinal: 818000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
DeviceFactory::start (paw-engine) gets a spawner, so that the sandbox factory submits its wait to Jobs (crates/paw-core/src/jobs.rs). After ADR 0111 (TASK-381) lands. (follow-up of TASK-544)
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
2026-12-01: one builder takes 550, 551 and 552 as a bundle.

2026-12-01: done on branch task-550-jobs-followups (626fa9b, 0c01c0f): plugin loads are jobs (Spawner), the kernel-thread waits block on an end, a normalize keeps its peak in its handle. Review running.

On main in merge 1d320a7f81f4b (2026-12-01), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

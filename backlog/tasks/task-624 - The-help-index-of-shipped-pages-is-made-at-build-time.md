---
id: TASK-624
title: The help index of shipped pages is made at build time
status: Done
assignee: []
created_date: '2026-12-02T19:09:00Z'
updated_date: '2026-12-08T19:51:00Z'
labels:
  - agent:worker
milestone: m-23
dependencies:
  - TASK-623
priority: low
ordinal: 892000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
ADR 0126 point 2 (TASK-615): the index of the shipped pages with the hash of each page is built at build time; at start paw scans only pages of extensions that are not shipped or that changed; the idle job help goes.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A start reads the built index and scans no shipped page (a count)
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
On main in merge c2f3fba0782e4 (2026-12-08), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

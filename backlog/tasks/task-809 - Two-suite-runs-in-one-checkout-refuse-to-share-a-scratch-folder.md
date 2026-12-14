---
id: TASK-809
title: Two suite runs in one checkout refuse to share a scratch folder
status: Done
assignee: []
created_date: '2026-12-14T10:44:00Z'
updated_date: '2026-12-14T13:56:00Z'
labels:
  - agent:worker
  - tests
  - tooling
milestone: m-24
dependencies: []
priority: medium
ordinal: 1064000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found 12-14 by the release gate check: two tests/tools/suite.sh runs started at once in one checkout share target/test-scratch/parts/<part> and corrupt each other (a part ended with paw exit status 1 and a garbled FAIL line). Agents start a second run by mistake. The second run must refuse with a clear message (a lock on the scratch folder), or use its own folder.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A second suite.sh in the same checkout while one runs refuses at once with a message naming the running one, or runs in its own scratch folder; a test shows it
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
12-14 merged: flock lock on the scratch folder in suite.sh (exit 2, names the holder), devtools test, docs; orchestrator added util-linux to the dev shell and the devtools check.
<!-- SECTION:NOTES:END -->

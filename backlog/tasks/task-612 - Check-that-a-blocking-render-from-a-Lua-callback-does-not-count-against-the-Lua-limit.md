---
id: TASK-612
title: >-
  Check that a blocking render from a Lua callback does not count against the
  Lua limit
status: Done
assignee: []
created_date: '2026-12-02T14:17:00Z'
updated_date: '2026-12-02T19:08:00Z'
labels:
  - agent:worker
milestone: m-24
dependencies: []
priority: low
ordinal: 880000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
TASK-611 (12-02) added measure to the kernel waits that limit.tl wraps (paw.limit unhurried). In its test, api.render did not reach api.limit_watch. Find why: render may return a job and not wait (then nothing to do), or a module may keep api.render from before the wrap (then the limit can stop a long render).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The reason is named; if render can block a callback past the limit, it is wrapped and a test without time shows it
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
On main in merge 963da51a98dca (2026-12-02), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

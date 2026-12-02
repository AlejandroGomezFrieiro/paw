---
id: TASK-582
title: 'Help index: less memory'
status: Done
assignee: []
created_date: '2026-12-02T06:18:00Z'
updated_date: '2026-12-02T06:29:00Z'
labels:
  - agent:builder
  - perf
milestone: m-18
dependencies: []
ordinal: 850000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
When paw finds the manual (PAW_HOME, or the manual in the working folder), the help index adds about 60 MB to the Lua heap: 62 883 rendered lines are kept, 42 MB of them the rendered lines, and garbage up to 225 MB about 3 s after the start. Options: render a page when it opens and keep only its anchors and text for :helpgrep (a design change of :help, needs an ADR), or share one empty table for the lines with no links, codes or spans (measured -8 MB). From the start-time work of 2026-12-02.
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
2026-12-02: merged into TASK-583 (lazy by default), part 3.
<!-- SECTION:NOTES:END -->

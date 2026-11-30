---
id: TASK-509
title: 'Chain language: a macro link depth in dB is read as a percent'
status: Done
assignee: []
created_date: '2026-11-30T19:31:00Z'
updated_date: '2026-11-30T20:33:00Z'
labels:
  - agent:worker
  - bug
milestone: m-16
dependencies: []
priority: high
ordinal: 777000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found by TASK-284. In a chain text, a link depth with a unit (`macro ... -> #7.gain -6dB`) is read as -6%. docs/reference/chain-language.md shows `#21.drive +6dB`, so the documented form is wrong today. Read the depth in the unit of the target parameter (dB for a gain, Hz for a frequency, % without a unit), print it back the same, refuse a unit the parameter does not take with a clear diagnostic, and test the round trip (parse, print, apply, undo).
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
2026-11-30: worker started.

2026-11-30: fixed; a depth prints in the unit of its parameter (decided: keep the parameter's unit). Merges after RD-3.

On main in merge 3cff8e0eaae8 (2026-11-30), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

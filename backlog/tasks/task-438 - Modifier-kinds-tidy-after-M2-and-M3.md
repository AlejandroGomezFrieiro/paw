---
id: TASK-438
title: 'Modifier kinds: tidy after M2 and M3'
status: To Do
assignee: []
created_date: '2026-11-29T15:39:00Z'
updated_date: '2026-11-30T09:46:00Z'
labels:
  - agent:worker
  - modifiers
milestone: m-18
dependencies:
  - TASK-75.3
  - TASK-132
priority: medium
ordinal: 597000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Follow-ups from the reviews of TASK-75.2 and 75.3: (1) tag paw.modifier_kinds.clock @internal (a test seam), once the @internal tag of TASK-132 is on main; (2) fields.rs returns 0 or "" for an unknown field name: add a test on each kind's table so a typo fails; (3) :export with stems repeats the unchanged message once per stem: say it once; (4) Session::unchanged also counts muted parts and misses Skipped::Newer entries; (5) an undefined kind gives two messages (Skipped::Waits and the count): give one; (6) remove the .expect of BuiltinKind::kind and SplitKindBuiltin::kind with a const KindId constructor in paw-types.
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
2026-11-30: moved from m-10 to m-18 for planning (owner agreed): long-horizon, nothing in m-15, m-16 or m-17 waits on it.
<!-- SECTION:NOTES:END -->

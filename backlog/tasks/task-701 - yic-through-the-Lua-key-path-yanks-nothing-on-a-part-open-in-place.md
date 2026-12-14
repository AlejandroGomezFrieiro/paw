---
id: TASK-701
title: yic through the Lua key path yanks nothing on a part open in place
status: Done
assignee: []
created_date: '2026-12-07T13:40:00Z'
updated_date: '2026-12-14T01:09:00Z'
labels:
  - agent:worker
  - terminal-first
milestone: m-25
dependencies: []
priority: high
ordinal: 525
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found 12-07 by the work on p x c in the kernel: paw.keymap.feed('yic') on a part of a subproject open in place (za) yanks nothing, on main too. The kernel path is right. The Lua clip object does not apply the shift of the block.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 yic by the Lua key path on a part open in place yanks the clip the block shows; a test with real keys
- [ ] #2 Use the same block shift for a mapped `yic` and the native key. Compare registers with a nonzero offset and a nested selection.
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
12-14: merged (review round: nested, transpose, cursor.clip doc; merge check all passed).
<!-- SECTION:NOTES:END -->

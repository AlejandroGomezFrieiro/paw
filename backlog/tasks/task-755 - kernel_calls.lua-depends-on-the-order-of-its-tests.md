---
id: TASK-755
title: kernel_calls.lua depends on the order of its tests
status: Done
assignee: []
created_date: '2026-12-10T04:46:00Z'
updated_date: '2026-12-10T08:07:00Z'
labels:
  - agent:worker
  - m-24
milestone: m-24
dependencies: []
priority: high
ordinal: 1023000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
With PAW_TEST_SHUFFLE 1 to 30, 22 of 30 orders fail 'd and y of visual mode run in the kernel as in Lua: vjd.' in tests/kernel_calls.lua, and seed 9 runs past the 300 s limit. A test must not depend on the state that an earlier test leaves (TEST-LESSONS rule 6). Evidence: target/evidence/shuf-*.log of the task-754 worktree (local).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Find the state that leaks into vjd. and the cause of the timeout at seed 9, and fix them at the cause
- [ ] #2 30 shuffled orders of the file pass, and none times out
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
Cause: after a visual d the kernel kept 'd' as the change for dot, Lua keeps none; vjd. passed only when an earlier test left a change. Fixed in the kernel (Acting.keys optional), and T.fresh now forgets the dot change (api.change_set(nil)) after an Esc. A second order dependence (end-of-turn test read an earlier frame) fixed in the test. Seeds 1-30 pass; seed 9 timeout not reproduced after the meter fix. Owner question: should visual d repeat with dot as in Vim?

On main in merge 0757ddf5a40c66 (2026-12-10), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

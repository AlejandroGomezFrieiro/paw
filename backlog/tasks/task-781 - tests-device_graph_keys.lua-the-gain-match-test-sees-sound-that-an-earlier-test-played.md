---
id: TASK-781
title: >-
  tests/device_graph_keys.lua: the gain match test sees sound that an earlier
  test played
status: In Progress
assignee: []
created_date: '2026-12-13T12:15:00Z'
updated_date: '2026-12-13T12:34:00Z'
labels:
  - agent:worker
  - tests
milestone: m-24
dependencies: []
priority: high
ordinal: 1036000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Batch gate 12-13 at 60b0c4f, shuffle seed 61513: tests/device_graph_keys.lua:397 'nothing played yet' got 'matched the loudness of 1 device over the 0.0 s that played since the window opened', want 'play the song first ...'. The same seed fails at f7753a5, so it is old and depends on the order of the tests in the part: an earlier test leaves played sound or meter state that the next test reads. Run: PAW_TEST_SHUFFLE=61513 cargo nextest run -p paw-lua-suite --profile lua -E 'test(=tests/device_graph_keys.lua)' (after . tests/tools/env.sh; paw_ready).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The part passes with seed 61513 and 20 other shuffled seeds
- [ ] #2 The cause is fixed where it is: the test that leaves state puts it back (T.after), or the gain match counts only what played since the window opened, if that is the product bug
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
12-13: product bug: = matched from stale device loudness when nothing played since the window opened (devices_keys.tl ~1446). Fix 6667b5d + test with real keys; seed 61513 + 20 seeds pass; mutation shown. Orchestrator review OK.
<!-- SECTION:NOTES:END -->

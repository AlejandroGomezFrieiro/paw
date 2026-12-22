---
id: TASK-977
title: >-
  Plugins: the LV2 loader test panics when another test named the main thread
  first
status: To Do
assignee: []
created_date: '2026-12-21T17:21:00Z'
updated_date: '2026-12-22T07:18:00Z'
labels:
  - tests
milestone: m-24
dependencies: []
priority: high
ordinal: 1249000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The debug guard debug_assert_main_thread (crates/paw-plugins/src/lib.rs) keeps the thread of the first register call in a OnceLock. The tests of paw-plugins run on many threads: whichever test registers first names its own thread, and a later test on another thread that calls lilv panics with 'a call that only the main thread may make came from another thread'. Repro: cargo test -p paw-plugins --lib fails 2 of 3 runs with an_lv2_plugin_whose_library_does_not_load_gives_the_reason_of_the_loader (and sometimes the_scan_tells_its_progress...), depending on the order the threads run. It fails on main without any branch. Quarantined until the fix. Fix direction: the tests that call lilv run on the thread that register named (one thread for the plugin tests), or the guard is per test instead of a global OnceLock.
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

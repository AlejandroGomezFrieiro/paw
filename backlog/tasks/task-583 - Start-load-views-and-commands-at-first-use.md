---
id: TASK-583
title: >-
  Lazy by default: core features, bundled extensions and the help index load at
  first use
status: To Do
assignee: []
created_date: '2026-12-02T06:18:00Z'
updated_date: '2026-12-02T07:04:00Z'
labels:
  - agent:builder
  - perf
milestone: m-18
dependencies: []
ordinal: 851000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Lazy loading exists for extensions since TASK-3 (runtime/lua/paw/lazy.tl: manifest triggers cmd, keys, event, kind, view; stubs; first use runs as one undo step; :extensions says why it loaded). Three gaps make the start heavy again (start-time work of 2026-12-02: 257 modules at start against 143 on 2026-11-21, 88 M more instructions; the help index about 60 MB of Lua heap):
1. Core: runtime/lua/paw/init.lua requires every module (173 requires). Features that not every session uses load at start: paw.export, paw.insert, paw.nest, the piano roll's takes, lanes and singer, the graph view's keys. Give the core the same stubs as extensions (one mechanism, not a second one), so a core command, key or view loads its module at first use.
2. Bundled extensions: only 6 of 26 manifests give triggers (doctor, drums, mixdiag, notation, plugstate, tutor). Give each the triggers it can have, and name the reason for each one that must load at start.
3. Help index: when paw finds the manual it keeps 62 883 rendered lines (about 60 MB of Lua heap, garbage up to 225 MB after the start). Build the index on first :help, K or :helpgrep, render a page when it opens, keep only anchors and text for :helpgrep; or at least share the empty tables (measured -8 MB).
Also: bench/daws/paw.sh runs paw from a scratch folder (orchestrator choice 2026-12-02: the DAW comparison measures the same work as the other DAWs; the help index has its own number in the profile).
Design first: a proposed ADR for the core stubs and the help index (a change of :help). A guard that does not depend on the machine: the count of modules that an empty start loads, under a budget.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A proposed ADR: the core uses the stubs of lazy.tl; the help index on demand
- [ ] #2 An empty start loads at most the modules of 2026-11-21 plus a named list, guarded by a test that counts modules
- [ ] #3 Each bundled extension has triggers or a named reason to load at start
- [ ] #4 The help index takes no memory before the first help use, and less after it; numbers before and after
- [ ] #5 bench/daws/paw.sh runs from a scratch folder; DAWS.md says so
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
2026-12-02: re-measure the open and heap numbers after m-23 R2 (TASK-588); the chord analysis holds 24 MB of the heap at start (bench/RESULTS.md 2026-12-02).
<!-- SECTION:NOTES:END -->

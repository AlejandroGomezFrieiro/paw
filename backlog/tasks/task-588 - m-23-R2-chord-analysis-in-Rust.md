---
id: TASK-588
title: 'm-23 R2: chord analysis in Rust'
status: Done
assignee: []
created_date: '2026-12-02T07:04:00Z'
updated_date: '2026-12-02T09:04:00Z'
labels:
  - agent:builder
  - perf
  - m-23
milestone: m-23
dependencies: []
priority: high
ordinal: 856000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The built-in chord provider and its index in Rust, updated from the change list of an edit (ADR 0116). paw.harmony API unchanged; paw.harmony.provide stays for other providers (Rust calls Lua only for them). The harmony.* nodes of paw.derived go. A Lua test that no mirror of model data grows with the project (heap growth per note under a fixed bound). Target: Lua heap after start 36.8 MB to <= 14 MB; paw.open 1 755 M to <= 1 000 M instructions and 57 MB Lua to <= 20 MB (new baseline: main has the start fix of TASK-579); bench/profile/harmony.lua hash equal. Measure with bench/profile drive.py keys --alloc --counters and drive.py heap before and after (instructions and kB of Lua: load-independent). Read ADR 0120 (architecture/decisions) and the TASK-586 section of bench/RESULTS.md.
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
2026-12-02: spawned (m-23, ADR 0120).

2026-12-02: reported on branch task-588-r2-chord-analysis-rust (9b38d2e). Lua heap after start 36 804 to 13 119 kB; paw.open 1 778-1 800 M to 995-1 008 M instructions; Lua allocated by paw.open about 60 to 25.6 MB (target 20 MB not met: harmony allocates 13 kB, the rest is the first arrange draw, limit.tl, open events, nest.tl). Same chord and key hashes on the bench project, the demo and 4 random songs. In review (whole-song read per edit, about 20 ms on 50k notes).

2026-12-02: review sent back: a provisional stack result (an extension job that has not run) is kept by the index and generation does not clear it; indentation; keep the error-in-job test of paw.derived; harmony_fresh allocates per call. Follow-ups in a new ticket.

2026-12-02: review fixes d2af7c7 (Reading::provisional; Generations {finished, restacked}; the index keeps no provisional notes and places again only parts with a provisional result or stacks; tests/derived.lua back with the error-in-job test; harmony_fresh allocates nothing), merges d569497, e2726c8. Spot-checked; merge after TASK-592.

On main in merge 51cd6a9fafd8b (2026-12-02), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

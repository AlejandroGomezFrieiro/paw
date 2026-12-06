---
id: TASK-615
title: 'Design: bounded and predictable memory and time for Lua in paw'
status: Done
assignee: []
created_date: '2026-12-02T15:59:00Z'
updated_date: '2026-12-06T07:59:00Z'
labels:
  - agent:builder
  - design
milestone: m-24
dependencies: []
priority: high
ordinal: 883000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Owner 2026-12-02: the leanest DAW and media editor in the terminal has no random memory spikes. Today's fixes patched symptoms of design gaps; this ticket finds and solves the gaps.

Symptoms on 12-02:
- TASK-609: the collector job (runtime/lua/paw/collector.tl) stops LuaJIT's collector between its slices; a script wait left it stopped and guides_howto grew to 4 GB (fixed for waits only).
- TASK-614: one long turn runs with the collector stopped (open).
- TASK-613: each paw.lang.check type-checks the runtime's 100k lines of Teal from source (500 MB garbage), and compile keeps a 250 MB environment (open).
- TASK-611/612: the Lua limit (runtime/lua/paw/limit.tl, crates/paw-core/src/watchdog.rs) reads the wall clock and exempts kernel waits by a hand list; measure was missing, render is unclear; load makes callbacks fail.
- Healthy test parts peak at a median 74 MB but p90 692 MB and 2.1 GB for guides_howto.

Scope: the whole memory and time model of the Lua side (kernel Lua state, collector, slices, limit, lang/Teal toolchain, what work runs in-process, what the views allocate per key), in line with ADR 0120 (Rust owns data and hot paths).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A diagnosis that names the design causes, with measurements (heap, RSS, allocations per key and per command) on the large project and on the heavy test parts
- [ ] #2 A target design with stated invariants (bounds on memory and time, and who enforces them), as proposed ADR(s) in .orchestrator/pending-arch
- [ ] #3 Alternatives considered, including radical ones, with measured or prototyped evidence for the choice
- [ ] #4 A migration plan as tickets sized for one agent each, in order, with the tests that guard each invariant (no time, no load)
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
Owner decisions 2026-12-02: lua_memory default 1 GiB (soft size half); the Lua limit counts CPU time of the kernel thread; user Teal compiles in a tool process (first load after a change waits); stall report after 10 s (log line + one warning). ADRs 0123-0126 wait for the Opus review before acceptance.

On main in merge 963da51a98dca (2026-12-02), set Done by tools/board-sync.sh.

T1 and T2 no longer wait (ADR 0128). 0128 needs points 1, 2 and 4 of ADR 0125.
<!-- SECTION:NOTES:END -->

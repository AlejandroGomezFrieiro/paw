---
id: TASK-589
title: 'm-23 R3: search index in Rust'
status: Done
assignee: []
created_date: '2026-12-02T07:04:00Z'
updated_date: '2026-12-02T09:17:00Z'
labels:
  - agent:builder
  - perf
  - m-23
milestone: m-23
dependencies: []
priority: high
ordinal: 857000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Notes and clips evaluated in Rust; the fields that extensions add stay Lua callbacks; the query parser may stay Teal. Target: <leader>fg 1 478 M to <= 300 M instructions, 34 MB to <= 3 MB Lua, heap after it +31 MB to <= +3 MB; /c17 and n 111-133 M to <= 50 M. Measure with bench/profile drive.py keys --alloc --counters and drive.py heap before and after (instructions and kB of Lua: load-independent). Read ADR 0120 (architecture/decisions) and the TASK-586 section of bench/RESULTS.md.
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

2026-12-02: reported on branch task-589-r3-search-index-rust (ded8251). <leader>fg 1 192 M to 303-310 M instructions, 59.8 to 10.0 MB Lua; heap after the keys +37.5 to +4.8 MB; /c17 123 to 74-78 M; n 85 to 54-56 M. The rest is arrange frames under the picker (R1). paw.derived search index and query/tree.tl gone; Rust runs core-field tests (search.rs), Lua the rest. Trade-off: broad queries build nodes per call (paw.query note 2.1 to 31 MB). In review.

2026-12-02: review sent back: tests/search.lua removes the core fields note vel and clip name and does not put them back (later queries ran in Lua); find_notes clip set; grep try; a comment. Accepted: /c17, n and <leader>fg Lua kB targets belong to R1 (re-measure after R1). The search has no Rust index (a scan per query): record in architecture 04/11 at merge. The api_schema.json claim of the report was wrong (main was current).

2026-12-02: review fixes 47873df (core fields restored; query_fields in the leak check with core_kept), note_find takes a clip list, grep reads guard deleted clips and parts; 7645683, merge 3abf303, 7224fac (api_schema.json regenerated: main lacked the live API). Merge after TASK-588.

On main in merge f3b1ac8ee8720 (2026-12-02), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

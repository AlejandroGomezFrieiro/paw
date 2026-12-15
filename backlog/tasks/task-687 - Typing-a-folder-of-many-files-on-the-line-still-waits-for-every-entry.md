---
id: TASK-687
title: 'Typing a folder of many files on the : line still waits for every entry'
status: Done
assignee: []
created_date: '2026-12-07T04:30:00Z'
updated_date: '2026-12-15T03:47:00Z'
labels:
  - agent:worker
  - terminal-first
milestone: m-25
dependencies: []
priority: medium
ordinal: 650
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the fix of the slow suite parts: with an empty start of a name (just after a /), completion still reads the metadata of each entry: e /tmp/ with 76000 entries takes 0.3 s. Completion needs only the folder flag (free from the entry type on Linux), not the time of the last write. Also add a test row for a symlink to a folder (the one changed is_dir path).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 e /tmp/ completion reads no mtime (read_dir option or a cap), with a Rust test
- [x] #2 A completion test row with a symlink to a folder
- [x] #3 Share the directory source with TASK-705. A stale result cannot replace a newer prefix or reopen the list after Esc.
- [x] #4 Typing a path in a folder of 10000 entries allocates under 4 MiB per key (lua_heap counts); completion lists lazily or in Rust (from TASK-705)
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
12-15 PO: TASK-705 merged into this ticket (same directory source, AC3 already named it). One worker does both.

12-15 from TASK-676: path completion now keeps the last folder it listed and filters it while the stem grows and the folder mtime is unchanged (commands.tl entries_of), so a typed path reads each folder once. What is left for this ticket: the one read of a huge folder (/tmp with 80951 entries: 0.3 to 0.5 s for that key) is one stat per entry (dir_entry in crates/paw-core/src/api/system.rs) plus all candidates sent to the list. The 676 builder recommends a read_dir option that skips the metadata (a paw.api contract change), not a cap on the list, so Tab can still reach every entry.

12-15 merged after a review round: path completion of the : line is in the kernel (path_complete.rs, dir_listing.rs); read_dir gets metadata = false; paw.command option paths (PathCompleter enum, unknown name refused); cmdline_matches_path takes one PathMatches table. A key in a folder of 10000 entries: 9.7 MB of Lua heap to about 11 kB; nothing capped. Includes the AC of TASK-705.
<!-- SECTION:NOTES:END -->

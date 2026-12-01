---
id: TASK-537
title: Memory grows about 9 MB a second while a song plays
status: Done
assignee: []
created_date: '2026-12-01T07:25:00Z'
updated_date: '2026-12-01T10:29:00Z'
labels:
  - agent:builder
milestone: m-6
dependencies: []
priority: high
ordinal: 805000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found by the DAW bench on 2026-12-01 (main 431afecbc613, the flake's release paw, terminal in a pty, examples/demo-song.lua in a loop, --audio null). Resident memory: 152 MB at 5 s, 286 MB at 20 s, 503 MB at 45 s, 900 MB at 90 s; RssAnon grows, file-backed stays near 33 MB. With the song stopped it stays at 98 MB for 30 s. The bench of 2026-11-19 measured 38 MB for the same run, so a change since then keeps something per block, per turn or per frame while the transport runs.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The cause is found and named in the notes (the allocation that is never freed, with its call path)
- [ ] #2 Memory of the demo song looping for 120 s stays flat after the first seconds (a test or bench check that fails on the leak)
- [ ] #3 bench/memory.lua or a new check catches a growth while playing, so the leak cannot come back unseen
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
2026-12-01: builder spawned.

2026-12-01: root cause found by the orchestrator. grid.rs Spare::give pushes the empty buffers that live_keep leaves in live_before; the pool is a stack, so when a redrawn part comes before a kept part the full buffers are buried and every live frame allocates new ones in cells_into (heaptrack: live_begin/live_end via render_live). From TASK-113 (2026-11-22). Not mimalloc (a system-malloc build leaks the same); the Lua heap after a full collect is flat at 80 MB. Skipping empty buffers and capping the pool keeps RSS flat. The builder makes the fix with a regression test.

2026-12-01: fixed (Spare takes only buffers with memory; the seal trims it to what the next frame takes). Unit test fails on the old code (129 MB after 400 frames); bench/memory.lua play: 197 kB per 1000 frames after, 142 MB before; dev build 84-95 MB for 120 s. Merge queue first.

On main in merge acc47d5e4f513 (2026-12-01), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

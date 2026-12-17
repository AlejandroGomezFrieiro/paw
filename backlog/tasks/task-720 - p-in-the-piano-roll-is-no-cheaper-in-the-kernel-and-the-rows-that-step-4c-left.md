---
id: TASK-720
title: >-
  p in the piano roll is no cheaper in the kernel, and the rows that step 4c
  left
status: Done
assignee: []
created_date: '2026-12-08T13:40:00Z'
updated_date: '2026-12-17T15:40:00Z'
labels:
  - agent:worker
  - terminal-first
milestone: m-25
dependencies: []
priority: medium
ordinal: 625
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the review of the roll's x p P in the kernel. (1) p costs 19.5 to 23.7 M warm against 18.5 to 19.4 M by a proxy before (the same binary with the native roll off). Causes seen by reading, not proved: api/keymap.rs edit clones the whole Native on each key; roll::edit clones RollWindow; paste clones the register value to build Held; paste reads the pitch map again after the paste (rows_read 4 against 3). Measure against a release build of the base, and cut the clones. (2) Missing rows: voice rows for an empty list, one note, and notes that start together with different lengths; a paste from a register yanked in clip A while the roll edits clip B; a paste into a locked clip; a message row for a kernel-made message (yanked) and one for an unmarked message that stays at a key. (3) A last message shown again gets a fresh Shown with goes_at_key false, so the roll keeps it until its time ends, where the old rule cleared it at the next key.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 p in the roll costs less than before, against a release build of the base (counters_warm, 3 runs)
- [x] #2 The rows of (2) exist, each with a mutation seen to fail
- [x] #3 A message shown again in the roll goes at the next key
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
Reviewed: release medians of p now 15.3 M (base) vs 15.3 M (branch), 3 runs, 5-10% spread: the cost the ticket saw (19.5-23.7 M against 18.5-19.4 M) is gone on main; the clone cuts give no measurable gain but make the code simpler (Rc<Native>, no register re-parse). AC1 closed on this evidence (decided). AC2 rows with mutations, AC3 message shown again in the roll goes at the next key (test with real keys).

Merged (f8b62eb).
<!-- SECTION:NOTES:END -->

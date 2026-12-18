---
id: TASK-863
title: >-
  Targets and the hand in the arrange view: finds of slices and edges, numbers
  on targets, grab mode for clips
status: To Do
assignee: []
created_date: '2026-12-16T11:19:00Z'
labels:
  - agent:builder
  - ux
  - keys
  - size-M
milestone: m-27
dependencies:
  - TASK-862
  - TASK-237.1
priority: high
ordinal: 1119000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Design: ADR 0188 and backlog/docs/designs doc-3 (changes R1 to R13). Scope: R2 (f F t ; , with s for a slice start, e for the end of a sound, c for a clip edge on any part; the slices of each audio clip of the part), R3 (paw.opt.relativetarget: numbers 1 to 9 over the next targets, on by default), R5 (the hand: i on a clip holds the whole clip at the point, and each motion moves the held point; handles 0 ^ $ o s O ~ > < j k; limits that name their cause; 250 ms of sound for each move; Ctrl-u puts back; Esc is one undo step; . repeats the grab), R7 (I A in visual mode), R12 for these keys. Owner decisions 2026-12-16: i holds the whole clip; i on a clip no longer starts insert mode; at a join the hand holds one edge and O adds the touching one; numbers on by default. Until the onsets job of a file ends, fs finds only the starts of sound, and the message says so.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Lua tests with real keys: fs, Fs, fe, fc, ts, ; and , land on the exact target; 3fs and d3fs work; a find with no target gives a message
- [ ] #2 Lua tests with real keys for the hand: each handle, each limit and its message, O at a join, ~, j k, Ctrl-u, one undo step at Esc, 'nothing changed', and . on another clip
- [ ] #3 fs i h Esc puts a hit inside a clip on the grid line before it, and the clip start keeps its offset (the snap offset of other DAWs)
- [ ] #4 Golden screen: the numbers on the targets, the held clip, the hidden sound dim while an edge is held
- [ ] #5 docs/reference keys.md, arrange-view.md, grammar.md, insert-mode.md and options.md tell it; Vale reports 0 alerts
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

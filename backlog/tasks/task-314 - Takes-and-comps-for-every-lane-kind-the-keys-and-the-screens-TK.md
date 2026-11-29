---
id: TASK-314
title: 'Takes and comps for every lane kind: the keys and the screens (TK)'
status: Done
assignee: []
created_date: '2026-11-23T16:02:00Z'
updated_date: '2026-11-29T21:15:00Z'
labels:
  - agent:builder
milestone: m-17
dependencies:
  - TASK-309
references:
  - architecture/decisions/0026-takes-and-comps-for-every-lane.md
  - architecture/decisions/0003-one-view-two-frontends.md
priority: medium
ordinal: 573000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Bundle TK of backlog/docs/designs/architecture-plan.md V2.7 step 6 (phase 4). The model is from LA. Takes fold under any lane (za); [ and ] step the active take; a visual selection and <localleader>c comp that range to the take under the cursor; K on a comp range names the take and its seed (ADR 0026, owner round 4.5). A MIDI note that crosses a comp boundary stays whole from the take where it starts. Golden screens first. Do not run it beside B6 (views/arrange*.tl).

This ticket has a title and a description only. The product owner adds the acceptance criteria when its phase starts, from backlog/docs/designs/architecture-plan.md and the ADRs in the references. One Opus agent does the bundle.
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
Lane heads: the piece takes and the head take; the header half of draw_take_row leaves arrange.tl (design: backlog/docs/designs/lane-heads.md)

Rows build on the one time axis (ADR 0035, TASK-325): no row computes a column from a beat on its own.

Time motions (ADR 0036 proposed, backlog/docs/designs/time-motions.md): LA a lane kind declares its time base and atom, lane rows use paw.timegrid and the motion layer; TK take and comp edges are objects for w/b/e, comp ranges exact; VD grid=frame and the frame atom; PR1 the roll's grid follows the song's bars, cursor in song ticks (TASK-329).

PO 2026-11-29: built, waiting for the merge (behind the merge chain).

Review 2026-11-29: send back. The whole-note rule is clip-wide, not per comp edge; MIDI export and two extensions ignore it; ADR 0063 needs a rewrite. Fix brief: .orchestrator/jobs/TASK-314-fix.txt

2026-11-29: a fix builder works on the review findings.

2026-11-29: the fix round is in (85ee16b3): whole notes only at an inner edge of a comp, the outer end and a trim cut (a kernel rule); paw.notes.as_played is the one reader for midifile, notation and sections; ADR 0063 rewritten. An opus review runs.

2026-11-29 review of the fix round: sent back. The stored whole_notes flag goes stale after a trim, a delete, a move or a paste of another piece, so a note plays past the end of the comp or into a gap (playback and MIDI export agree, both too long). Direction: a whole note plays only to the end of its run of joined pieces, computed where the notes are read. RPP and DAWproject export cut the note that paw plays whole; they read through as_played. The same builder fixes.

2026-11-29: round 3 is in (94526ba6, main merged): the stored flag is gone; Clip.comp says only which comp a piece belongs to; the run of touching pieces is computed at read by one rule for the sync, as_played and the RPP and DAWproject exports (they write the full length and list each such note). An opus review runs.

2026-11-29 review of round 3: sent back for one small fix; the run rule is right. Two back-to-back instances of a nest join their comp runs in the sync (the copies keep one comp), so playback and as_played disagree; each instance copy gets its own comp. Also a cache test that really fires, and three ADR lines.

2026-11-29: round 4 is in (8cc80b6a, main merged): each block of a nest gives its comp pieces their own comp (a sync test); the cache test keeps the first piece pointer-equal and fails without the reach compare; a looped clip reaches only its length, as the sync cuts at each repeat. The orchestrator checked the round; it waits for the merge tree.

2026-11-29: after MX-2 and marks B merged, the branch conflicts in sync/clips.rs and the keys; the builder merges main.

2026-11-29: main merged after MX-2 and marks B (503eeffa); merge checks run.

On main in merge c24da4f5 (2026-11-29), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

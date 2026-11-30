---
id: TASK-442
title: >-
  Takes in the model: ClipLane.takes and one Comp replace clip.meta.takes, for
  nest clips and custom clip kinds too
status: Done
assignee: []
created_date: '2026-11-29T17:45:00Z'
updated_date: '2026-11-30T08:09:00Z'
labels:
  - agent:builder
  - takes
milestone: m-17
dependencies:
  - TASK-314
priority: medium
ordinal: 706000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The first take keys keep the takes of a clip in clip.meta.takes and use whole_notes. The lane model must hold them: ClipLane.takes and one Comp. Nest clips and clips of an extension kind get takes in the same way.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 clip.meta.takes is gone. A clip lane keeps its takes in ClipLane.takes and its comp in one Comp, saved and loaded with the project
- [ ] #2 whole_notes is removed
- [ ] #3 A nest clip and a clip of a custom clip kind can have takes, with a test for each
- [ ] #4 Old projects need no reader (no backward compatibility before the release)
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
2026-11-29, from the TASK-314 fix round: this ticket also moves the take keys (za, ] [, \c, :take.comp, K, the take lanes, describe) from clip.meta.takes onto ClipLane.takes and active, adds Comp to the model, makes the sync slice the lane by the comp with the inner-edge rule (ADR 0063), then removes Clip.whole_notes and paw.takes.keep_notes_whole; an old project with meta.takes still opens. Also: roll_context.tl and harmony/song.tl read notes through paw.notes.as_played, and whole_notes joins the harmony cache key.

2026-11-29, from TASK-314 round 3: the field is now Clip.comp (the id of the clip that the comp cut; membership only), not whole_notes; a note plays to the end of its run of touching pieces of the same comp, computed at read (model/comps.rs reach, paw.notes.reach and as_played; ADR 0063). Where this ticket says whole_notes, read comp; it removes Clip.comp and paw.takes.start_comp when the comp of the model gives the run rule. The harmony cache key holds the reach.

2026-11-30: TASK-463 and TASK-442 are one piece of work (takes in the kernel's lane model). One builder builds both on branch task-463-takes-in-the-kernel.

2026-11-30 report: takes kept in the kernel (Clip.takes, ten clip_take* API functions, lazy reads; a take step is one edit); MIDI takes save as take files beside the clip; old meta takes convert at load; nest and custom kinds get takes. Dev bench: roll ]t+[t 656 to 27 ms, arrange 580 to 7 ms, comp+undo 592 to 66 ms. Takes stay on the clip, not ClipLane.takes (ADR 0078 proposed argues it). An opus review runs.

2026-11-30 review: send back, three data-safety findings: a subproject held only by a take goes to unused at save (and a cycle through a take passes the check); a refused clip_takes_set changes the clip before it refuses; a missing take file stops the open of the whole project. Soft: cues and part import convert old takes, a kind check, a problems line in place of a refusal, lazy snapshot, a 40 000-note bench row. ADR 0078 accepted in principle (takes on the clip). The same builder fixes.

2026-11-30 fix round in: take contents count for subprojects held (and cycles); a refused clip_takes_set changes nothing; a missing take file leaves out that take with a problems line; cues and part import convert; kind check; 40 000-note row (roll ]t+[t 59 ms). Merged in the scratch tree; merge checks, then the queued flake check.

2026-11-30 merged with TASK-463 (44375e0a117). AC#1 as built: clip.meta.takes is gone; a clip keeps its takes in Clip.takes and a comp stays Clip.comp, saved and loaded with the project (ADR 0078 accepted).
<!-- SECTION:NOTES:END -->

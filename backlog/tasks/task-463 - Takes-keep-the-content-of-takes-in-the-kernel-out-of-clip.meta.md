---
id: TASK-463
title: 'Takes: keep the content of takes in the kernel, out of clip.meta'
status: Done
assignee: []
created_date: '2026-11-30T00:42:00Z'
updated_date: '2026-11-30T08:09:00Z'
labels:
  - perf
  - agent:builder
  - follow-up
milestone: m-17
dependencies: []
priority: high
ordinal: 727000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Takes of a MIDI clip keep their notes in clip.meta (TASK-314, ADR 0063 notes). Each clip read converts the notes of all the takes to Lua, and a take step copies and writes all of them. On 10 000 notes with 4 takes (dev build) the take step ]t takes far over 100 ms, in the roll (TASK-426) and in the arrange view on main. Move the content of takes into the kernel as lane takes of the model, read lazily, with an ADR; this is the takes-model item of TASK-442 and may join bundle RD. Bench rows in bench/RESULTS.md give the numbers before and after.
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
2026-11-30: TASK-463 and TASK-442 are one piece of work (takes in the kernel's lane model). One builder builds both on branch task-463-takes-in-the-kernel.

2026-11-30 report: takes kept in the kernel (Clip.takes, ten clip_take* API functions, lazy reads; a take step is one edit); MIDI takes save as take files beside the clip; old meta takes convert at load; nest and custom kinds get takes. Dev bench: roll ]t+[t 656 to 27 ms, arrange 580 to 7 ms, comp+undo 592 to 66 ms. Takes stay on the clip, not ClipLane.takes (ADR 0078 proposed argues it). An opus review runs.

2026-11-30 review: send back, three data-safety findings: a subproject held only by a take goes to unused at save (and a cycle through a take passes the check); a refused clip_takes_set changes the clip before it refuses; a missing take file stops the open of the whole project. Soft: cues and part import convert old takes, a kind check, a problems line in place of a refusal, lazy snapshot, a 40 000-note bench row. ADR 0078 accepted in principle (takes on the clip). The same builder fixes.

2026-11-30 fix round in: take contents count for subprojects held (and cycles); a refused clip_takes_set changes nothing; a missing take file leaves out that take with a problems line; cues and part import convert; kind check; 40 000-note row (roll ]t+[t 59 ms). Merged in the scratch tree; merge checks, then the queued flake check.

On main in merge 44375e0a117 (2026-11-30), set Done by tools/board-sync.sh.

2026-11-30 merged (44375e0a117); merge checks passed (the Rust run was rerun after a fault in the orchestrator's merge-check flag: 1054 passed); nix flake check passed through the queue. ADR 0078 accepted; ADRs 0026, 0063, 0074, the glossary (clip take, lane take), 05 and 08 updated.
<!-- SECTION:NOTES:END -->

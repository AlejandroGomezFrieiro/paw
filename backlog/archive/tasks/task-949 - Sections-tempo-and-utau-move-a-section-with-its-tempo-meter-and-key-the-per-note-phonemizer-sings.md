---
id: TASK-949
title: 'Sections and tempo: move a section with its tempo, meter, key and region'
status: To Do
assignee: []
created_date: '2026-12-19T13:46:00Z'
updated_date: '2026-12-30T20:31:00Z'
labels:
  - agent:builder
  - sections
  - utau
  - bug
milestone: m-25
dependencies: []
priority: high
ordinal: 1221000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The repro of each item is in the third evaluation, review-3.md section 4 (the problem number in brackets).
1. [P5] One idea of a section: the sections extension sees the song's regions (or regions move with their clips). \SH and :section.move move the tempo and meter changes, key changes and the region with the section, or ask, and say what they did. Today it took 11 commands and a Lua file to move a bridge.
2. [P6] :tempo.move takes the change at the cursor, or names the change it takes.
3. [P17] A command removes a key change (today only paw.harmony.remove_key).
4. [P4] The per-note phonemizer is sung: :note.set po=Spanish on an English part, then gR, sings es/ phonemes. The language warning catches Spanish on an English phonemizer with fewer clues (two a clip).
5. [P11] No false 'N notes cannot be sung' after a transpose (the notes show en/w en/iy, :copen has none).
6. [P17] :utau.phonemizer shows its list in a pager, not only :messages, and the garbled name DiDiffSingerGermanMarzipanPhonemizerr is right. The start has no CUDA DETECTOR error and path lines from the engine.
7. [P16] Touch by keys rides: + and - in touch extend the ride while keys come, not a 0.6 s bump each; after the pass the fader follows the lane and does not keep the last value.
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
Symphonic review (second reviewer, the symphonic review (review.md of the eval folder symph), section 11 bugs and section 9 messages; [B n] is its bug number):
8. [B9] :utau.preset changes only the first clip that was opened, not the clips of the selection (vic, then :utau.preset vib_gentle).
9. 'render failed for phrase … CutOffBeforeOffsetError' names the note, the alias and the oto line.
10. utau: the engine ships under the name the docs give; an English part gets an English phonemizer by default; the CUDA DETECTOR line is not an error.

Design done and accepted 2026-12-19: backlog/docs/designs/sections-tempo-utau.md. Build tickets come from part 5 of the page when the owner says go.

After wave 3: TASK-964 fixed the section length by its own meter and the second region of one name on conversion; TASK-965 fixed the language warning of item 4 (one warning per part with the command). Left: items 1, 2, 3 (a section moves with its tempo, meter and key; :tempo.move; remove a key change), 4 (the per-note phonemizer sings), 5, 6 and 7. TASK-946 (in progress) covers non-ASCII lyrics.

2026-12-22 board clean-up: this ticket is items 1, 2, 3 and 7 now. The utau items 4 and 5 went to TASK-981 (milestone utau). Item 6 is done (TASK-957's wave and TASK-973), and items 8, 9 and 10 are in TASK-964, 973 and 981. It does not wait for TASK-973 any more.

Archived 2026-12-30: each item that was left is on main. A section move takes tempo, meter, key and region (:section.move!, sections README), :tempo.move and :key.remove exist (tempo.md, harmony.md), and a touch ride goes on between keys (option touch_ride).
<!-- SECTION:NOTES:END -->

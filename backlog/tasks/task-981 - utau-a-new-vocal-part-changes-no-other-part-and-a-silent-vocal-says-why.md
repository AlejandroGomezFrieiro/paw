---
id: TASK-981
title: 'utau: a new vocal part changes no other part, and a silent vocal says why'
status: Done
assignee: []
created_date: '2026-12-21T21:59:00Z'
updated_date: '2026-12-23T13:19:00Z'
labels:
  - bug
  - agent:builder
  - utau
milestone: m-28
dependencies:
  - TASK-973
priority: high
ordinal: 1253000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the fifth song review, section 4 (the problem number in brackets).
1. [3] Adding a vocal part (:utau.harmony, <Space>ut) gives a new voice number to every later part, and all of them are sung again. Cause: assign_voices in extensions/utau/lua/utau/init.lua gives a new part the first number that no part BEFORE it uses, so it takes the number of the next part, and the change goes down the list. Collect the numbers of all parts first; only a part with no number or a second use of one gets a new number. When a copy and its source have the same number, the source keeps it. The time in the review (5 min 7 s) was measured on a busy machine: do not use it as a target, count the voices and phrases that change.
2. [4] A line with notes and no sound shows 'ready 36 final', and gR and :utau.restart do not help (Lead Vox, bars 83 to 87). The engine log has 'phonemizer error ... Unrecognized phoneme', which never comes to the screen or :copen, though the README says so. See what the renders-and-errors work of TASK-973 already covers, and do the rest: the problem goes to :copen with note, bar, lyric and reason; 'ready' counts only phrases that have sound; gR does not answer from the cache of a failed phrase.
3. [12] The language warning calls the English word 'fade' Spanish because its clip is mostly Spanish. Warn only for the words that are Spanish.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A test adds a harmony after the first of several vocal parts: each other part keeps its voice number and no phrase of it is asked for again
- [ ] #2 A phrase that the phonemizer refuses is in :copen with its note, bar, lyric and reason, and the part is not 'ready'; a test with a fake engine answer shows it
- [ ] #3 gR sings a phrase that failed again, not from the cache
- [ ] #4 An English word in a mostly Spanish clip gets no warning
- [ ] #5 Each error of a phonemizer has a message of the protocol with the clip, the note and the reason: no phonemizer error is only a line of the log
- [ ] #6 A phrase whose sound is all silence is not 'sung': it is marked with a reason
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
2026-12-22, from the code and the engine log of the review: item 1 is not a new render. assign_voices clears M.received for the part, so paw drops the audio that it has, and the status says 'rendering 23 final': the engine is done and paw waits for the audio again. The engine then answers from its cache on disk. The renumbering is still the cause to fix. Item 2: the log has 10396 phonemizer errors from MachineLearningPhonemizer, and the protocol has no message for them (only RenderFailed has a note).

2026-12-22, third symph review, item 10: :utau.phonemizer DE VCCV on an English voice says 'each note can be sung now', then '202 notes cannot be sung', and never names the language. The first line must wait for the answer of the engine, and a phonemizer of another language than the voice must warn. The errors of the engine ('Sound file missing. .../F#4 275.wav', 'Failed to parse') still have no note and no bar.

2026-12-22, from TASK-949: (a) the per-note phonemizer is sung: :note.set po=Spanish on an English part, then gR, sings es/ phonemes (check with the real engine, TASK-945 is the same check). (b) No false 'N notes cannot be sung' after a transpose.

2026-12-22: second review MERGE at 011dc9b8. Before the release the owner hears one song with a repeated line, a breath alone and a note of volume 0. The per-note phonemizer needs a real voicebank (TASK-945).

On main in merge e33358178d8dbb (2026-12-23), set Done by tools/board-sync.sh.

On main at 8eb50d61fea3e3 (2026-12-23), not pushed. merge-check all passed (Rust 1874/1874, full Lua suite), nix flake check passed (1847/1847), suite plugins freeze sampler interop 8/8.
<!-- SECTION:NOTES:END -->

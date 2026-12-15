---
id: TASK-820
title: Run the utau singing test once with a built engine
status: To Do
assignee: []
created_date: '2026-12-14T21:41:00Z'
updated_date: '2026-12-15T06:46:00Z'
labels:
  - agent:builder
  - vocal
  - needs-owner
milestone: m-18
dependencies: []
priority: medium
ordinal: 1075000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The vocal editor step 4 (utau sings in the piano roll) has an engine test in extensions/utau/tests_singing.lua (the phoneme row, + moves a phoneme 5 ticks) that skips without paw-utau-engine. No engine is built on the agents' machine (nix build .#utau-engine, about 600 MB) and no voicebank exists outside the owner's OpenUtau folder, which tests must not touch. Run it once with a scratch HOME: PAW_UTAU_ENGINE=<engine> PAW_UTAU_OPENUTAU_DIR=<folder with a test voicebank> tests/tools/suite.sh only 'piano roll shows the phonemes'. Also listen to an English line (twin-kle star) and a Spanish line with a join (dón-de_es-tás): the join is sent as one syllable (dees); ADR 0172 decision 10 says a phonetic hint. Check that the singer name shows (kind_singer cache keyed on events.stamp).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The engine test passes once, with the commands in the ticket notes
- [ ] #2 An English and a Spanish line sing right, or a ticket names what is wrong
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

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
Owner steps (the agents' machine has no engine and no voicebank; tests must not read the owner's OpenUtau folder, so a copy goes in a scratch folder):
1. Build the engine once (about 600 MB): nix build .#utau-engine -o target/utau-engine
2. Copy the test voicebank to a scratch folder: S=$(mktemp -d); mkdir -p "$S/Singers"; cp -r "$HOME/.local/share/OpenUtau/Singers/Kitane sno act5 VCV" "$S/Singers/". Another singer: add PAW_UTAU_TEST_SINGER=<its folder name> to step 3.
3. Run the engine test: PAW_UTAU_ENGINE=$PWD/target/utau-engine/bin/paw-utau-engine PAW_UTAU_OPENUTAU_DIR="$S" tests/tools/suite.sh only "shows the phonemes". The suite gives the test a scratch HOME and XDG folders. A skip prints its reason (engine not found, did not start, voicebank not installed).
4. AC2, by ear: open paw with the same two variables, :part.add vocal, \Vs a singer, put four notes in the roll and type the lyrics with \w.
   - English, :utau.phonemizer with an English phonemizer of the engine's list: twin- kle twin- kle. Expected: the engine gets twinkle + twinkle +.
   - Spanish, a Spanish phonemizer: dón- de_es- tás. Expected: dóndeestás + +.
   - A Japanese VCV voicebank sings other languages badly: for a fair check use an English or a Spanish voicebank. Check that the part shows the singer's name.
5. Say what you heard; I file a ticket for each fault and close this one with the test output in the notes.
Variables: extensions/utau/tests_singing.lua (top), the scene helper extensions/utau/images/make/engine.sh.
<!-- SECTION:PLAN:END -->

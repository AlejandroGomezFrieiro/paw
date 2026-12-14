---
id: TASK-820
title: Run the utau singing test once with a built engine
status: To Do
assignee: []
created_date: '2026-12-14T21:41:00Z'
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

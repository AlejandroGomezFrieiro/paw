---
id: TASK-826
title: Make the utau GIF again, in the piano roll
status: To Do
assignee: []
created_date: '2026-12-14T23:20:00Z'
updated_date: '2026-12-15T06:47:00Z'
labels:
  - agent:worker
  - utau
  - docs
  - needs-owner
milestone: m-18
dependencies: []
priority: low
ordinal: 1081000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The old utau editor and its GIFs (tui-utau, tui-utau-editor) are removed. The scene extensions/utau/images/make/tui-utau.sh is rewritten for the piano roll but was not run: it needs paw-utau-engine and a voicebank, and the agents' machine has neither (see the engine check ticket TASK-820). Run it with the paw-gifs skill, review the GIF, and add it with its image line to extensions/utau/README.md.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 tui-utau.gif shows a vocal clip singing in the piano roll and the README shows it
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
Depends on steps 1 and 2 of TASK-820 (the engine and the voicebank).
1. With target/utau-engine built (TASK-820 step 1), run the scene: nix run .#gifs -- tui-utau. Its helper extensions/utau/images/make/engine.sh finds the engine (PAW_UTAU_ENGINE, else target/utau-engine), copies the singer "Kitane sno act5 VCV" (else UTAU_SINGER) from $PAW_UTAU_OPENUTAU_DIR, else $HOME/.local/share/OpenUtau, into the scene's scratch folder, and only reads the original. Without either it prints skipped and the reason.
2. The GIF is written as extensions/utau/images/tui-utau.gif. For a first look, NOCOPY=1 in front of step 1 writes it to target/test-scratch/media and not into the repository.
3. The scene shows :part.add vocal, \Vs kitane, :utau.phonemizer japanesevcv, the melody pasted, Enter into the roll, \w sa-ku-ra sa-ku-ra ya-yo and the phoneme row.
4. Tell me it is made: a paw-worker reviews the GIF by the paw-gifs skill, adds its image line to extensions/utau/README.md, and commits both.
<!-- SECTION:PLAN:END -->

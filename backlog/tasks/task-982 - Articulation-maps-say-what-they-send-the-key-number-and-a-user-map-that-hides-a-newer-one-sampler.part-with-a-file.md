---
id: TASK-982
title: >-
  Articulation maps say what they send: the key number, and a user map that
  hides a newer one; :sampler.part with a file
status: Done
assignee: []
created_date: '2026-12-21T21:59:00Z'
updated_date: '2026-12-22T10:27:00Z'
labels:
  - bug
  - agent:worker
  - extensions
milestone: m-25
dependencies: []
priority: high
ordinal: 1254000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the fifth song review, section 4 (the problem number in brackets).
1. [1] Keyswitches of MODO BASS 2 went out one octave low (key 18, not 30). The bundled map is right (middle_c = C3). The song used a copy of the map in the user's config folder, made before that fix, with middle_c = C4. It hides the bundled map with no word. K shows 'sent as ks=F#0' and no number, so the user cannot see the fault. K gives the key number of the keyswitch that is sent. K on the part or :art.map, and :checkhealth or the doctor where maps are checked, say that a user map hides a bundled map of the same name, and name both files. Do not change the user's file.
2. [9] :sampler.part <file> adds the part and says 'this device has no presets of its own', with a traceback in the log, because the device is not ready. :sampler.part, a wait, then :sampler.load <file> works. The command must do what its README says.
3. [12] Guitarcatcher in the plugin picker gives 'Nothing matches.' with no reason. A plugin that failed its scan is named with its reason.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 K on a note with a keyswitch shows the key number that is sent, right for a map with middle_c = C3 and one with C4
- [ ] #2 A user map that hides a bundled map of the same name is named, with both files, and a test shows it
- [ ] #3 :sampler.part <file> loads the file; a test shows a device that is not ready at first
- [ ] #4 The picker names a plugin that failed its scan and gives the reason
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
2026-12-22: on main with waves 6 and 7 (merge checks, the Nix check and the sampler plugin tests passed).
<!-- SECTION:NOTES:END -->

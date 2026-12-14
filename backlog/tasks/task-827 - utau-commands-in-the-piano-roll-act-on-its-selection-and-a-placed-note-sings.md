---
id: TASK-827
title: utau commands in the piano roll act on its selection, and a placed note sings
status: To Do
assignee: []
created_date: '2026-12-14T23:21:00Z'
labels:
  - agent:worker
  - utau
  - vocal
  - ux
milestone: m-18
dependencies: []
priority: medium
ordinal: 1082000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The old utau editor is removed. Two behaviours it had are lost: (1) utau.batch, utau.preset, utau.retake and utau.timing took note=1 (the note under the editor's cursor); now they act on the whole vocal clip under the arrange cursor. A user in the roll with notes selected who types :utau.retake gets the whole clip. When the roll has the keys, pass its selection, or the note under its cursor, to these commands. The dead parameters batch.run/batch.preset which, renderer.retake opts.notes and renderer.timing which are there for it; use them or remove them. (2) The old editor sang a note as it was placed; in the roll only gh sings. With utau_audition on, a note placed with i (or step input) in a sung part sings once. Use the generic hooks (view.entering or a SingerKind hook), so core stays generic. Also lost by design: utau.bend and utau.flatten (use the pitd lane), utau.tuning by= (use :note.set tu=), :utau.note (use :note.set); say so in the utau README if it does not.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 In the roll, Vjj then :utau.retake<CR> retakes only those notes, by real keys
- [ ] #2 With utau_audition on, placing a note with i in a sung part sends one audition, shown by a test with no engine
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

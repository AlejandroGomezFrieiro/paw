---
id: TASK-1074
title: >-
  Notation: a bar that two clips share shows the notes and marks of both, and a
  deleted clip takes its tempo with it
status: To Do
assignee: []
created_date: '2026-12-30T20:53:00Z'
labels:
  - extensions
  - agent:builder
milestone: m-29
dependencies:
  - TASK-1054
priority: medium
ordinal: 1346000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Two faults that the work on the marks of a clip found. (1) A cut inside a bar leaves a bar with two clips. The full score shows only the notes and the marks of the clip that plays at the start of the bar, so the other notes are absent from the page and from the export. (2) A tempo mark (rit., a tempo) writes points in the tempo map of the song. When its clip is deleted, or cut so that the mark is on no page, the points stay and the song still slows down. The declared times of ADR 0287 tell the kernel where a mark is, not that it wrote a point of the song. notation.tempo knows it (wrote), but an extension that is not loaded cannot act. It needs a generic rule for a point of the tempo map that has an owner, so propose an ADR.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A clip cut inside a bar gives the same page and the same MusicXML as before the cut, for notes, rests, marks and tuplets
- [ ] #2 After a delete of a clip with a rit., the song plays the tempo that it had without the mark, and u gives all back; a point that the user changed by hand stays
- [ ] #3 The rule holds when the extension is not loaded, or the message tells what is left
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

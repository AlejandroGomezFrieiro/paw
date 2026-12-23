---
id: TASK-1004
title: >-
  utau: a muted vocal part keys a pre-fader side-chain, and a failed phrase is
  not sung again at each edit
status: To Do
assignee: []
created_date: '2026-12-22T09:31:00Z'
updated_date: '2026-12-23T18:24:00Z'
labels:
  - agent:builder
milestone: m-28
dependencies: []
priority: high
ordinal: 1276000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Left from TASK-991 and TASK-981 (2026-12-22). (1) A muted utau part that keys a pre-fader side-chain gives no sound in a render: extensions/utau/lua/utau/init.lua (the skip of muted parts, and in_span) and Session.cs leave it out. The core must tell a provider which muted parts key a heard device. A synth and a sampler part are right, with tests. (2) PublishLayout of the engine: note 5 of TASK-991. (3) Each edit of a clip queues its failed phrases again (ApplyPartPhrases), and each failure empties its cache, which waits for all running renders: a song with many failed phrases sings one at a time. Do not queue a failed phrase whose hash did not change; gR does. (4) Two small faults of the marks of silent phrases: a refused note before a silent phrase takes its mark, and a note with two silent phrases gets one mark while the status counts two.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 An export of a song whose muted vocal ducks another part sounds as the playback does, with a test on the fake engine
- [ ] #2 An edit of one note does not render the failed phrases of the other notes again, in a check of the engine
- [ ] #3 The marks and the count of the status agree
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
Fourth symph review (2026-12-23), item 8: item 1 is confirmed again. With the vocal muted, the guitars are at -18.5 LUFS, not ducked; unmuted, -23.2. A muted plugin part keys as it should.
<!-- SECTION:NOTES:END -->

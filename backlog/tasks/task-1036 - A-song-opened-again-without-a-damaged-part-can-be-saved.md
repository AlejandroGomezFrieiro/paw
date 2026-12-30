---
id: TASK-1036
title: A song opened again without a damaged part can be saved
status: Done
assignee: []
created_date: '2026-12-24T21:03:00Z'
updated_date: '2026-12-25T04:35:00Z'
labels:
  - agent:builder
milestone: m-25
dependencies: []
priority: medium
ordinal: 1308000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Reported by a builder (2026-12-24), not examined and not seen by the orchestrator. With a song open, cut one of its part files short, then :e <song> and <CR>: the song opens without that part. :w then refuses, because the part file 'changed outside paw'. With a new project before the :e, the save works. ADR 0271 and ADR 0278 give the rules of a part that is left out: a save keeps its files as they are.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A test with real keys shows it on the old code, or the ticket is closed with the reason
- [ ] #2 The save works and leaves the files of the damaged part as they are
- [ ] #3 A file that really changed outside paw after the open is still not written over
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
Closed: not a fault (2026-12-25). With a song open, :e of the damaged song fails and the old song stays open; <CR> opens the damaged song only when the open project has no parts (runtime/lua/paw/defaults/keys.tl:1086). So :w tried to save the old song, whose part file was cut, and was right to refuse. In each of the eight cases that the builder ran, the cut file kept its bytes and the save did the right thing. The misleading pages and the key are TASK-1042.
<!-- SECTION:NOTES:END -->

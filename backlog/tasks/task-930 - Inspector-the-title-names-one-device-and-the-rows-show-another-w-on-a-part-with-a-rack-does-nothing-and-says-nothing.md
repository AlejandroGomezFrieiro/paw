---
id: TASK-930
title: >-
  Inspector: the title names one device and the rows show another; w on a part
  with a rack does nothing and says nothing
status: Done
assignee: []
created_date: '2026-12-18T21:36:00Z'
updated_date: '2026-12-19T10:08:00Z'
labels:
  - agent:worker
  - devices
  - bug
milestone: m-25
dependencies: []
priority: medium
ordinal: 1202000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Second evaluation, session 16. Vox Bus (EQ then compressor), w: the title says 'Inspector  Compressor' but the visible rows are the EQ's; the compressor's rows come into view after some j. On Bass DI (Surge, a rack, a band split) w does nothing and gives no message. Also f then Enter on a row makes an undo step 'show Threshold first on the card of Compressor' (see the ticket of small UX faults) while the docs say f finds a parameter.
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
On main in merge 75e53030973b54 (2026-12-19), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

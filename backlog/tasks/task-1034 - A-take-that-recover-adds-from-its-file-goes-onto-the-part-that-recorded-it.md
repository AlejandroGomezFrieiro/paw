---
id: TASK-1034
title: A take that :recover adds from its file goes onto the part that recorded it
status: Done
assignee: []
created_date: '2026-12-24T19:57:00Z'
updated_date: '2026-12-30T20:25:00Z'
labels:
  - agent:worker
milestone: m-25
dependencies: []
priority: medium
ordinal: 1306000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Seen in a run by the reviewer of the safety copy of takes (2026-12-24), main too. :recover offers a sound file of a take that no clip uses. For the part 'Lead Vox' the file is 'Lead-Vox-take1.wav', but import_take in runtime/lua/paw/autosave.tl changes a space to _ and looks for that. So the take goes onto a new part at beat 0, and not onto the part that recorded it. docs/reference/recording.md says that it goes onto that part. Use one function for the name of a file from the name of a part, and look at names with accents, slashes and two parts with one name.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A test with real keys: the take of a part with a space in its name comes back on that part
- [ ] #2 The writer of the file name and the reader use one rule
- [ ] #3 The user page is true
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
Stopped at the owner's request (2026-12-25). The work is finished and reviewed on the branch task-1034-recovered-take-part (29a4db1829b0d2). Merge checks and the plugin suite passed on the main of before; nix flake check was stopped before its end. Left: merge main, run the full checks again, land. The two texts for the architecture documentation are in the report.

On main in merge b18d08f9263ae8 (2026-12-30), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

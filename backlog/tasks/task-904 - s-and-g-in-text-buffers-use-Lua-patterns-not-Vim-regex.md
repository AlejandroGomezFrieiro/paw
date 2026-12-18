---
id: TASK-904
title: ':s and :g in text buffers use Lua patterns, not Vim regex'
status: Done
assignee: []
created_date: '2026-12-18T14:16:00Z'
updated_date: '2026-12-18T19:34:00Z'
labels:
  - agent:builder
  - buffers
  - feedback
milestone: m-25
dependencies: []
priority: medium
ordinal: 1176000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found by the user evaluation of 2026-12-18 (a 51-part song). ':%s/0 ---/0 ---/' broke 22 lines (- is a Lua quantifier). In paw://parts, :g is the note query, so ':g/Pad Lift/s/.../' failed. Text buffers take Vim regex for :s and Vim's :g, or the difference is told plainly in the message and the docs.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Test: :%s/0 ---/0 ---/ in paw://parts changes nothing; :g/Pad Lift/ in a text buffer selects the lines that contain it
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
Merged 2026-12-18 with the evaluation fixes (owner: merge without the flake check to start the second evaluation).
<!-- SECTION:NOTES:END -->

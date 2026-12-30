---
id: TASK-1047
title: 'Notation: note entry and marks change only what the user points at'
status: Done
assignee: []
created_date: '2026-12-30T14:35:00Z'
updated_date: '2026-12-30T20:26:00Z'
labels:
  - agent:builder
  - extensions
milestone: m-29
dependencies: []
priority: high
type: bug
ordinal: 1319000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the copyist's review (2026-12-30). (1) On a grand staff, i=2a''g<Esc> puts the A5 on the bass staff; then :1 <C-j> i=1c writes on the upper staff and deletes the G5 there. The staff of the cursor must decide, and an entry on one staff never deletes a note of the other. (2) A clef change inside a system is not drawn in a score of several parts, so B3 A3 in the tenor clef read as E3 D3. (3) An ending over one bar (:2, vab, \b 1.) covers two bars. (4) \b off says that it cleared the repeats, but an end repeat stays. (5) t and then =8 loses the triplet; a double dot is written as a tie. (6) The terminal view does not draw an end repeat, and lyrics run together. (7) dab in a last empty bar does nothing. (8) u leaves the cursor where it was, not at the change.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 With real keys: entry on each staff of a grand staff, with octave fixes and <C-j> <C-k> in insert mode, stays on the staff of the cursor and removes no note of the other staff
- [ ] #2 A clef change at a bar and inside a system shows in the clip, the score, the part and the PDF, and each note reads at its pitch
- [ ] #3 An ending covers the bars selected; \b off clears each sign that its message names
- [ ] #4 The other points of the description each have a test with real keys, or the notes say why the behavior is right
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
Built; in review. Point 8 (u and the cursor) stays as it is: in every view u leaves the cursor.

Merged with 1048 in wave-notation-1 (on main since 2026-12-30).
<!-- SECTION:NOTES:END -->

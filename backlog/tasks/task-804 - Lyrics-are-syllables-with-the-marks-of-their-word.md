---
id: TASK-804
title: Lyrics are syllables with the marks of their word
status: Done
assignee: []
created_date: '2026-12-14T10:18:00Z'
updated_date: '2026-12-14T21:06:00Z'
labels:
  - agent:builder
  - utau
  - lyrics
milestone: m-25
dependencies:
  - TASK-803
priority: medium
ordinal: 1059000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Step 2 of 6. Vocal editor plan (ADR 0172, accepted 12-14). The design, the keys and the tests are in .orchestrator/reports/TASK-794.md part 6 and ADR 0172. Owner 12-14: c stays the change operator on a sung clip (lyrics on \w); a phoneme start moves in ticks (not ms).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 paw.lyrics splits twin-kle, dón-de_es-tás, kana and [..] as the ADR says; the sheet's :w is one undo step; a word across a phrase break and waiting syllables work (tests/lyrics.lua)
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
12-14 merged after a review round: paw.lyrics split/join/place (hyphens, _ joins, kana with small kana and ー, CJK, Hangul, [...], + read as -, punctuation stays with its syllable), the lyric sheet (:lyrics, \L, :w direct as one undo step), waiting syllables in clip.meta.lyrics.waiting. ADR 0172 decision 7 words changed: :w applies at once.
<!-- SECTION:NOTES:END -->

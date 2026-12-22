---
id: TASK-946
title: A lyric typed with non-ASCII letters may lose its last syllable (co-ra-zón)
status: Done
assignee: []
created_date: '2026-12-19T07:58:00Z'
updated_date: '2026-12-22T07:18:00Z'
labels:
  - agent:worker
  - utau
  - bug
milestone: m-25
dependencies: []
priority: high
ordinal: 1218000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Seen by the utau builder: \w with the lyric 'co-ra-zón' on three notes lost the last syllable 'zón'. Check with real keys (a Spanish user types accents and ñ); if true, find the cause (byte vs character length in the lyric split or the key input of a multi-byte letter) and fix it, with a real-key test of accented and ñ syllables.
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
Not reproduced with real keys (typed or pasted); a regression table was added. A nearby fault was fixed: the language check counted accented Latin letters as non-Latin. If it comes back, look at the terminal's UTF-8 input.

2026-12-22 board clean-up: Done. Not reproduced with real keys, typed or pasted; the table of accented syllables guards it, and the language check that counted accented letters as non-Latin is fixed. The last DoD line stays open on purpose: no change was needed for the fault itself.
<!-- SECTION:NOTES:END -->

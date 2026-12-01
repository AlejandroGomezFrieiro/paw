---
id: TASK-427
title: Piano roll lyrics and producer controls (PR7)
status: Done
assignee: []
created_date: '2026-11-29T11:39:00Z'
updated_date: '2026-12-01T02:32:00Z'
labels:
  - agent:builder
  - ux
  - bundle
milestone: m-17
dependencies:
  - TASK-424
  - TASK-316.1
priority: high
ordinal: 520000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Bundle PR7 of the piano roll design (backlog/docs/designs/piano-roll.md, part 18 "Lyrics and producer controls"; the owner approved the design and its recommendations on 2026-11-29). Bundle PR7. Milestone m-17. Label `agent:builder`. Size L. Waits for RD (TASK-316) and PR4. Read the design first: its golden screens are the targets, blessed in tests/roll_ux.lua with a real-key test beside each.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 `controls` in `paw.producers.define`. Producer lanes and fields of the note line.
- [ ] #2 The phoneme row with `]p` `[p` `+ -` `c` `x`. `\w` and `:note.set lyric=`. `gR`.
- [ ] #3 A producer that is absent: read-only, with `absent:` and `K`.
- [ ] #4 A stub producer in `tests/`, with no outside program.
- [ ] #5 Golden screens `singer-80` and `singer-120`.
- [ ] #6 The utau README says which keys of its vocal editor now come from the roll. The extension decides when to move (Q7).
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
2026-11-30 PO: the dependency is the first step of RD (TASK-316.1, the producer registry with controls and the kernel lock), not the whole bundle.

2026-12-01: the TASK-450 builder continues here, based on the TASK-450 branch.

2026-12-01: reported; ADR 0108 proposed. Decided: phoneme step 5 ms; lanes order phonemes, velocity, note line, curves; \w keeps one prompt open. In review.

2026-12-01: review: fix first (controls.singer reads the whole part per control per draw: cache by graph version, bench; \w keeps note ids). Sent back.

2026-12-01: review fixes done (singer cached by event stamp: 0 reads for w on a 500-point lane; \w keeps note ids; key-rule rows; no any). Merge queue after TASK-450.

On main in merge d9932d93d4d5 (2026-12-01), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

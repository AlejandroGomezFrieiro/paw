---
id: TASK-436.2
title: 'Marks B: one kind of mark in the runtime, the keys, the ruler and paw://marks'
status: Done
assignee: []
created_date: '2026-11-29T15:32:00Z'
updated_date: '2026-11-29T20:46:00Z'
labels:
  - agent:builder
  - marks
  - ux
  - keys
milestone: m-10
dependencies:
  - TASK-436.1
parent_task_id: TASK-436
priority: high
ordinal: 525000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Bundle of TASK-436. Design: backlog/docs/designs/marks.md, part "6.2 Ticket B". ADR 0058. Owner answers 2026-11-29: ma is one undo step; 'a keeps the part and `a goes to it; ]' [' stop at marks only; m Enter names the mark at the cursor; a new sync mark holds its seconds.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 `ma` in the arrange view and `'a` in the piano roll go to the same beat. A test with the real keys proves it. A second test proves that `` `a `` also goes to the part, and a third that `g'a` leaves the jump list as it was.
- [ ] #2 `m Enter` names the mark at the cursor, puts a new named mark where there is none, and shows the name of today in the prompt. `ma` on the beat of a named mark gives it the letter. Tests with the real keys prove the three cases.
- [ ] #3 `:mark Hit kind=sync note="door slam"` sets the fields, and a `sync` mark holds its seconds. `:mark kind=cue` changes one field of the mark at the cursor. `:k a` sets `a`.
- [ ] #4 `K` in the column of a mark shows each field of the mark, as in screen 4.4.
- [ ] #5 `:e paw://marks` shows the lines of 2.13. `:w` after a change of a name, a kind, a note and a new line applies all as one undo step. `<Space>re` opens the buffer at the line of the mark at the cursor.
- [ ] #6 `mA` in a subproject and `'A` from the song go inside the subproject, at the mark. A test with the real keys proves it.
- [ ] #7 `:delmarks Solo`, `:delmarks a-c` and `:delmarks!` act as in 3, and `:delmarks!` keeps the uppercase marks.
- [ ] #8 `'[`, `']`, `'<`, `'>`, `'^`, `'"`, `m'` and `` m` `` act as in 2.5, and the project file does not change when they are set.
- [ ] #9 `]'` `['` stop at marks only, and `` ]` `` `` [` `` also go to the part. The tests of `]'` as a motion (`d]'`) pass.
- [ ] #10 `u` after `ma` removes the mark, and the message names it.
- [ ] #11 `g"`, `gx` and `<Space>fm` are not mapped, and `g'` has its meaning of Neovim. `tests/keys_constitution.lua` passes.
- [ ] #12 The ruler shows `s Solo`, `a`, `◇Hit` and the key change `♮Dm` over the bars, as in screen 4.2. A test of the ruler at 80 columns proves it.
- [ ] #13 `paw.markers` is gone. Each caller of 5.3 uses `paw.marks` or `paw.regions`. The MCP server, `interop`, `musicops`, `notation`, `projdiff` and `sections` pass their tests. `tools/mcpscore.sh --changed-since main` passes.
- [ ] #14 The DAWproject export writes `note` as `comment`, and the import reads it back. The MIDI file export writes `kind=cue` as `FF 07`, and the import reads it back. The RPP export names the fields that RPP does not keep in its report. Tests of `interop` and `paw.midifile` prove each.
- [ ] #15 `paw.extmarks` replaces the old `paw.marks`, and `rulerplus` and its tests use it. `paw --clean --no-plugins -l tools/apidoc.lua check` passes.
- [ ] #16 The docs change: `docs/reference/markers.md` becomes `docs/reference/marks.md` (marks, their fields, regions, key changes), and `grammar.md`, `ruler.md`, `piano-roll.md`, `harmony.md`, `keys.md`, `key-rule.md`, `export.md`, `narrowing.md`, `subprojects.md`, `lists-edited-as-text.md`, `midi.md`, the two how-to guides of the ruler, `extensions.md`, the READMEs of `interop` and `rulerplus`, and the lessons of the tutor change. The report gives the search for `marker`, `g'`, `g"`, `gx`, `paw.cues`, `paw://markers` and `paw.marks.`.
- [ ] #17 The report lists the GIFs that show a changed key: the scene scripts in `docs/images/make` that use `g'` or a marker.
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
2026-11-29: an agent builds this on branch task-436.2-*.

2026-11-29: the builder reports it done (d64bf02b): paw.marks and paw.regions, the keys and the five owner answers, :mark, :marks, :delmarks, K, paw://marks, two ruler rows, exports; the full Lua suite passes. ADR 0067 proposed. It conflicts with marks C in midifile.tl and two docs: the builder merges main, then an opus review.

2026-11-29: main merged (e9ebabf0), the conflicts with marks C resolved keeping both; the checks pass. An opus review runs.

2026-11-29 review: merge, no hard findings. Before the merge the builder fixes: a held mark uses the tempo of its own timeline; the MCP mark tool adds to the song unless it names a nest; :delmarks abc removes the set ones; tests of one undo step for paw://marks and the mark commands.

2026-11-29: the four fixes are in (9ba1775d, main merged): a held time comes from its own timeline's tempo map; the MCP mark tool works on the song; :delmarks removes the set letters and names the others; undo tests. Merge checks run.

On main in merge a90368d4 (2026-11-29), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

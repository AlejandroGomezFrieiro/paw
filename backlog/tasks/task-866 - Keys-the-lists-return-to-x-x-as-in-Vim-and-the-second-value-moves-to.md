---
id: TASK-866
title: 'Keys: the lists return to ]x [x as in Vim, and the second value moves to } {'
status: Done
assignee: []
created_date: '2026-12-16T11:34:00Z'
updated_date: '2026-12-16T13:57:00Z'
labels:
  - agent:builder
  - keys
  - ux
  - size-M
milestone: m-27
dependencies: []
priority: high
ordinal: 1122000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
ADR 0191 (owner 2026-12-16: keep Vim muscle memory, in general). Reverse the key move of ADR 0144: each )x (x list key returns to ]x [x (the table of ADR 0144, in the core and each bundled extension), the phrases of ADR 0188 are ]f [f and the next clip of the lane in an editor is ]z [z. The second value of each view moves from ] [ to } { (at once, nowait; no key starts with } or {). The score's octave move becomes its second value on } {. z] z[ stay the grid. Text buffers keep Vim's { } paragraph motions. paw.keyrule.broken() checks the new rule. Change AGENTS.md rule 3, docs/reference/key-rule.md, keys.md and each page, lesson of the tutor and GIF that shows these keys, in the same work. No alias for the old keys.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 tests/keys_constitution.lua: paw.keyrule.broken() reports nothing over the core and each bundled extension, with rows for ]x [x lists and } { second value
- [x] #2 Lua tests with real keys in the arrange view and the piano roll: } changes the second value at once (pan, velocity), and ]q goes to the next quickfix entry; 3]q and d]' work
- [x] #3 A search of README.md, AGENTS.md, docs/, extensions, the tutor and .claude/skills for the old keys )q (q )' )c )t )f and the second value on [ ] finds nothing stale; the report gives the search
- [x] #4 The GIFs that show these keys are made again (paw-gifs)
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [x] #1 Each acceptance criterion is met, and the notes give its evidence
- [x] #2 Tests: each change of behavior has a test (real keys for a UX change); tests are sealed and do not depend on time; prune-tests is applied
- [x] #3 Checks pass: clippy 0 warnings, tlcheck, luacheck, fmtcheck, testlint, layers, apidoc check, Vale 0 alerts on changed Markdown
- [x] #4 Docs: each page the change made untrue is fixed; the notes give the stale-docs search; generated files are generated, not edited
- [x] #5 Architecture: a contract change is in the architecture documentation; a design change has a proposed ADR
- [x] #6 Report: it starts with Changes for the orchestrator (file, place, exact edit), then commits, evidence, tests to run after the build, before and after screens for a UX change, owner questions
- [x] #7 Hygiene: no ticket ids or backlog paths in tracked files; commit trailer; no process left running; paw-gui not touched
- [x] #8 Orchestrator: merged on main; affected tests and the full suite pass; the changes for the orchestrator are applied
<!-- DOD:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Merged (5848f49). Lists on ]x [x, second value on } { in core and each extension; keyrule and lint listkeys turned; AGENTS.md rule 3, about 40 pages, the tutor and 5 GIFs updated. Score octave also on Ctrl-d Ctrl-u (kept). Skill edits for the owner: paw-extension SKILL.md lines 54-55 and 169.
<!-- SECTION:NOTES:END -->

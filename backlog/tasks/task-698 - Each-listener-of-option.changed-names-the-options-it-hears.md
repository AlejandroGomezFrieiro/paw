---
id: TASK-698
title: Each listener of option.changed names the options it hears
status: Done
assignee: []
created_date: '2026-12-07T10:09:00Z'
updated_date: '2026-12-07T15:22:00Z'
labels:
  - agent:builder
milestone: m-23
dependencies: []
priority: high
ordinal: 966000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the merge of the kernel zoom (scroll and zoom keys in Rust): about 20 runtime modules (heads.tl, derived.tl, frontend/core.tl, ui.tl, keymap.tl and others) listen to option.changed for every option. So a kernel zi makes 0 key calls but still runs all those handlers in Lua at the end of the turn. ADR 0131 gives an event only to listeners; here every option has listeners. Give paw.on a filter of option names (or option.changed.<name> events), and move each runtime listener to the names it reads.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 T.input('zi') in a plain arrange view in a normal session (all runtime modules loaded): 0 key calls and 0 Lua handler calls of option.changed, unless a module reads the zoom
- [ ] #2 Each runtime listener of option.changed names its options; a test lists the listeners with no names and finds none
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
12-07: built (8873136; ADR 0149 proposed); zi 224-240M -> 170-182M; under review.

12-07 review: short round (threads not heard by the frontend state; ADR wording on zoom; off test; nil payload; star match).

12-07: round 2 done (bd94aa5): threads watched with a test; ADR zoom text fixed; paw.off test; star match aligned; nil payload; watch:start/finish 400 instr. Ready to merge.

On main in merge 1895f4cc65c39 (2026-12-07), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

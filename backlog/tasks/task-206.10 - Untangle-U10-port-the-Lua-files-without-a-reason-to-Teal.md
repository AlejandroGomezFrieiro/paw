---
id: TASK-206.10
title: 'Untangle U10: port the Lua files without a reason to Teal'
status: Done
assignee: []
created_date: '2026-12-16T13:57:00Z'
updated_date: '2026-12-18T07:00:00Z'
labels:
  - agent:builder
  - untangle
  - size-L
  - teal
milestone: m-22
dependencies:
  - TASK-206.8
  - TASK-206.9
parent_task_id: TASK-206
priority: high
ordinal: 1134000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Part U10 of the untangle run (wave 2). The decision log and the area lists are in .orchestrator/untangle (absolute path in the brief): decisions.md and the area file named here. Do the fixes: area-runtime.md F2 (dsp.lua, portable.lua and untyped.lua stay Lua). Behavior stays the same, except bugs that the refactor fixes; no backward compatibility. Port in steps, by churn times size, each step merges on its own.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Each named fix is done, or the report gives the reason to keep it
- [x] #2 The full checks of the merge pass; paw-gui is not changed
- [x] #3 The docs, ADRs and architecture lines of each changed contract are updated; Vale 0 alerts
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
PO 2026-12-17: depends on U9. U9 changes the same Lua files that this ticket ports to Teal. Start after U9 merges.

12-18: checkpoint 1 merged (0b5fd85): 17 files to Teal (defaults small files, stretch, params, device presets, part kinds, routes, audio, controls, device rows); any-allowed 37 -> 30. Groma rescan for the new .tl paths.

12-18: checkpoint 2 merged (c85e796): fx, ext, health, roles, defaults/transport, defaults/lanes to Teal; any-allowed 28.

12-18 final merged (44e78ac). The runtime is Teal except dsp.lua (FFI), portable.lua (runs before Teal) and untyped.lua. init.lua is init.tl; new paw.opening. Bugs fixed: :clip.transpose moved the notes of a clip over it; :complete.accept next took the whole suggestion. Follow-ups: TASK-884 (comments, paw.Untyped). Owner skill edits: .claude/skills/paw-code/layers.md:38,134 and .claude/skills/teal/SKILL.md:208 name paw/init.lua (now init.tl).
<!-- SECTION:NOTES:END -->

---
id: TASK-177
title: Editor subject by clip kind, and every view on window instances (B7)
status: Done
assignee: []
created_date: '2026-11-22T23:12:00Z'
updated_date: '2026-11-30T15:47:00Z'
labels:
  - agent:builder
milestone: m-10
dependencies:
  - TASK-304
  - TASK-476
references:
  - architecture/decisions/0018-parts-and-typed-lanes.md
  - architecture/decisions/0022-modifier-stack-ux.md
  - architecture/decisions/0003-one-view-two-frontends.md
  - backlog/docs/designs/architecture-plan.md
priority: medium
ordinal: 549000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Bundle B7 of backlog/docs/designs/architecture-plan.md (V2.9, V2.15; section 6.3 and m10-generalization-review.md 2.7 and 3). It keeps TASK-177 (window instances) and adds the editor subject.

The piano roll stops being the hub. paw.editor.define(clip_kind, view, impl) registers editors for a clip kind: several for each kind, one default (owner round 5.4). Ex ranges, the language servers, snippets, diagnostics, the quickfix list, locators and completion read the subject of the focused editor. Every view keeps window state on window instances (design backlog/docs/designs/window-instances.md; the spike TASK-130 is on main): the copy code in layout.tl goes. notation moves to Rust later (m-11): change only its window state.

No other bundle that edits layout.tl or the piano roll in its batch. Read first: the skill .claude/skills/architecture and the ADRs in the references. Size: L. One Opus agent.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 No module outside the piano roll imports its private Roll type; views:get("pianoroll") appears only in an allow-list that tools/privatepath.lua checks (the suite runs it)
- [ ] #2 A second note editor registered in a test (a minimal view) gets Ex ranges and diagnostics with real keys
- [ ] #3 No view keeps window state by copying fields; the copy code in layout.tl is gone
- [ ] #4 Two windows of each view keep their own state, by a test with real keys for each view that has window state
- [ ] #5 Frame times stay within the spread of main's, measured in bench/
- [ ] #6 Docs: the extension skill and the API reference are true; Vale reports 0 alerts
- [ ] #7 paw.editor.define(name, spec) with kinds, subject, placement (view, tool, program), title, default, view, program (ProgramSpec), exchange, live, returns (ADR 0087). Each field is checked, and an unknown field is refused with its name. paw.editor.current(kind) gives { editor, owner, lane, clip, take, cursor, selection }. Several editors for each kind, one default, and paw.opt.editors overrides it. The piano roll is the default of midi
- [ ] #8 :editor [name] and its picker, with real keys. An open of a tool or program editor gives a clear message until TASK-477 or TASK-478 lands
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
Board review 2026-11-23: still open. The spike (TASK-130) is on main (427c65d7): the piano roll uses window_instances. notation still calls paw.layout.window_keep (extensions/notation/init.lua:45). notation moves to Rust later (m-11): change only its window state, not its code. Size: M.

Lane heads (HD, TASK-323): the head key scope uses the key_scope of the editor subject; privatepath covers paw/heads/ (design: backlog/docs/designs/lane-heads.md)

2026-11-30: wait for TASK-476 (editors in three places: paw view, tool view, outside program), so that paw.editor.define gets its placement field in the first version.

2026-11-30: ADR 0087 accepted by the owner (editors in three places); criteria 1 and 8 follow it. Design: backlog/docs/designs/editors-in-three-places.md.

2026-11-30: a builder takes it on branch task-177-editor-registry (registry and fields by ADR 0087; tool and program placements give a message until TASK-477/478).

2026-11-30: reported; built, suite 205/205, checks pass. In review.

On main in merge adee49e43bfc (2026-11-30), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

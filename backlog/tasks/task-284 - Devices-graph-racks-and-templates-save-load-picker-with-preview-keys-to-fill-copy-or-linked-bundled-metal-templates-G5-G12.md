---
id: TASK-284
title: >-
  Devices graph: racks and templates (save, load, picker with preview, keys to
  fill, copy or linked, bundled metal templates) (G5, G12)
status: Done
assignee: []
created_date: '2026-11-23T11:58:00Z'
updated_date: '2026-11-30T19:48:00Z'
labels:
  - agent:builder
milestone: m-16
dependencies:
  - TASK-312.3
  - TASK-451
  - TASK-298
references:
  - architecture/decisions/0021-one-template-store.md
  - architecture/decisions/0031-templates-shape-content-linked.md
  - backlog/docs/designs/architecture-plan.md
documentation:
  - backlog/docs/designs/devices-graph.md
priority: medium
ordinal: 565000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The same chain goes on many tracks (four DI guitars, a vocal double), and a new user needs good starting chains. Templates are chain files (racks/*.chain) in three places: bundled, user and project. Design section 9.5. The bundled templates come from the skill mixing-mastering, references/metal.md, and use built-in devices only.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 :rack.save and :rack.load through the store (templates/rack/<name>.chain); the project layer wins a name clash, then the user, an extension, the bundle
- [ ] #2 The picker of a lists devices, presets and templates, with a preview of the outline, macros, keys to fill, latency and CPU
- [ ] #3 On load, a template fills its keys from the part names, shows the guesses, and an empty key is a diagnostic
- [ ] #4 A load is a copy; Ctrl-l or :rack.link makes a linked rack; :rack.update, :rack.reset, :rack.unlink, :chain.copy and :chain.link work, each one undo step
- [ ] #5 Part templates keep the part graph and the inserts of each strip
- [ ] #6 Bundled templates Parallel crush, Metal guitar bus, Drum bus smash, Scream vocal and Bass split, each with a checks block that passes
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
PO 2026-11-23 (cleanup for plan V2, architecture-plan.md): G5. A rack is a template of kind rack in templates/rack/ (ADR 0021, 0031). Unblocked by: B8 (TASK-298) and MX.

2026-11-30 PO: now depends on TASK-298 (B8, the Template trait in the core): its criterion 6 says this ticket builds on it, and the plan (V2.13) says racks wait for B8 and MX. TASK-298 waits on TASK-311 (B4), which is ready. The ticket is still true after today's merges: MX-3 is on main, DP3 (TASK-451) is in flight.

2026-11-30: templates come in two cuts; racks need the linked racks of the second cut (TASK-298.1).

2026-11-30: builds on paw.templates.link and paw.api.rack_redefine (ADR 0092, TASK-298.1).

2026-11-30: builder started. Decided: the :rack.* commands of the devices view run through paw.templates (ADR 0092), no second path; :rack.update is the pull of the rack's template, :rack.reset clears the overrides of one instance.

2026-11-30: reported; ADR 0094 proposed. Review: fix first. Decided: a rack template keeps its macros (targets mapped by device order and kind, an unmapped link is named in the message); one link path in paw.templates; a save test with a keyed device; the -- key Name convention in the chain language page. Sent back.

2026-11-30: fixes reported (macros kept and mapped, one link path through paw.templates.share, key test, chain fmt test). Merging.

On main in merge f6909cd1a52a (2026-11-30), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

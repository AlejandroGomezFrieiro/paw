---
id: TASK-311
title: Linked clips on Defs (B4)
status: Done
assignee: []
created_date: '2026-11-23T16:02:00Z'
updated_date: '2026-11-30T13:03:00Z'
labels:
  - agent:builder
milestone: m-10
dependencies:
  - TASK-75.2
  - TASK-420
references:
  - architecture/decisions/0031-templates-shape-content-linked.md
  - architecture/decisions/0032-project-folder-of-parts-and-lanes.md
  - architecture/decisions/0014-generic-modifier.md
priority: medium
ordinal: 571000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Bundle B4 of backlog/docs/designs/architecture-plan.md V2.2 and V2.11 (phase 3). Linked clips use Linked<NotesDef> and Defs of A1 in place of their own link type, with overrides for each instance (the stack). The files keep the linked definitions in linked/<kind>/ (ADR 0032).

This ticket has a title and a description only. The product owner adds the acceptance criteria when its phase starts, from backlog/docs/designs/architecture-plan.md and the ADRs in the references. One Opus agent does the bundle.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A linked clip uses Linked<NotesDef> and Defs of A1; the old link type of clips is gone, with no alias
- [ ] #2 Each instance has its own overrides as a stack; two instances of one definition play with different overrides, and an edit of the definition changes both
- [ ] #3 The folder keeps definitions in linked/<kind>/ (ADR 0032); a round trip of save and open keeps the links and the overrides; the golden folder file is updated with its reason
- [ ] #4 Undo of an edit of a linked definition is one step; validate refuses an instance that names a definition that does not exist
- [ ] #5 Start after TASK-420 (adopt) and TASK-75.2 (both touch model/modifiers.rs and model/linked.rs)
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
2026-11-30: a builder takes it on branch task-311-linked-clips-on-defs (AC 5 met: TASK-420 and TASK-75.2 are Done).

2026-11-30: the first builder stopped by accident after two commits; a new builder finishes it on the same branch.

2026-11-30 report: linked clips are instances of a NotesDef in Defs; files in linked/notes/; an old folder opens and :w moves the file; golden folder updated (a linked clip and a transposed instance); render gate identical; no ADR needed (ADR 0031, 0032). Opus review runs.

2026-11-30 review: send back. part_import_folder fails on a part folder with a linked clip (the link names are taken out only on open). Soft: a test of where an old link file goes, the settle rule, ids not saved, two plain comments. Queued for the next free builder slot.

2026-11-30: a builder takes the import fix.

2026-11-30 send-back done: part_import_folder links the clips by name (joins an equal link, takes a new name on a clash, a plain clip and a problem when the notes are missing); tests fail on the old code; soft items done. Read by me: merge after RD-1.

On main in merge 046e36a19060 (2026-11-30), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

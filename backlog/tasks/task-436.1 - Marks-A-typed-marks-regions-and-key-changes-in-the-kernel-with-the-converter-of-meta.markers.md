---
id: TASK-436.1
title: >-
  Marks A: typed marks, regions and key changes in the kernel, with the
  converter of meta.markers
status: Done
assignee: []
created_date: '2026-11-29T15:32:00Z'
updated_date: '2026-11-29T18:36:00Z'
labels:
  - agent:builder
  - marks
milestone: m-10
dependencies: []
references:
  - >-
    architecture/decisions/0058-a-mark-is-a-place-in-the-song-and-the-project-saves-it.md
parent_task_id: TASK-436
priority: high
ordinal: 524000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Bundle of TASK-436. Design: backlog/docs/designs/marks.md, part "6.1 Ticket A". ADR 0058. Owner answers 2026-11-29: ma is one undo step; 'a keeps the part and `a goes to it; ]' [' stop at marks only; m Enter names the mark at the cursor; a new sync mark holds its seconds.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 `project.toml` and `nest.toml` save and read `marks` with each field of 2.2, `regions` and `key_changes`. A Rust test saves and opens a project with each field, also an unknown `kind` and a `meta` table.
- [ ] #2 `project_get` and `project_set` take the three fields, and a change is one undo step.
- [ ] #3 The kernel takes off the second use of a lowercase letter in a timeline, and of an uppercase letter in the project, and the open message names the letter. A Rust test covers both.
- [ ] #4 A change of the tempo map gives each mark with `seconds` its beat again, and a mark with no `seconds` keeps its beat. A Rust test covers both.
- [ ] #5 The converter turns a project folder, a project in one JSON file and a safety copy with `meta.markers` into the three fields, by the table of 2.8, also for each nest. A Rust test has one entry of each row and keeps the ids and the colors.
- [ ] #6 `:scope.write`, `:nest.promote`, `:nest.new` and `:export project` move the three lists as in 2.9. The test of `markers_over` changes to typed lists.
- [ ] #7 The harmony reading reads `key_changes`. `mk` and `:key D minor at 17` write a key change. The tests of the harmony with key changes pass with no change of their keys.
- [ ] #8 The design of the model (`architecture/08-concepts.md`) has the three fields.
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
PO 2026-11-29: built, waiting for the merge (behind the merge chain).

Merged on main in f801af71 (2026-11-29).
<!-- SECTION:NOTES:END -->

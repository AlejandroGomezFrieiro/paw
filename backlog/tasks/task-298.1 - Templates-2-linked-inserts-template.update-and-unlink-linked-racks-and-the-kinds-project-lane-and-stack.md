---
id: TASK-298.1
title: >-
  Templates 2: linked inserts, :template.update and unlink, linked racks, and
  the kinds project, lane and stack
status: To Do
assignee: []
created_date: '2026-11-30T13:29:00Z'
updated_date: '2026-11-30T13:33:00Z'
labels:
  - agent:builder
milestone: m-10
dependencies:
  - TASK-298
parent_task_id: TASK-298
priority: high
ordinal: 746000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Cut 2 of TASK-298 (templates in the core). Cut 1 built the template family, the four-layer store, the kinds part, rack and export, the commands and the keys \Ti \Ts \Tr, and removed extensions/templates. Left: AC5 (insert linked keeps a link with overrides for each instance; a linked definition is copied into the project; :template.update and unlink; one undo step each; the builder of cut 1 plans \Tl link, \Tu unlink, \Tp pull, to match <Space>cl and <Space>cu of linked clips), AC6 (rack templates and linked racks of the devices graph use it; TASK-284 builds on it), and the kinds project, lane and stack of AC2 (stack goes with TASK-75.6, in m-18). ADR of cut 1: 0085.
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
2026-11-30, from the review of cut 1 (fold in): delete only by exact name, or ask first (find matches a part of a name, so :template.delete Bas trashes Bass); a save to the user folder that clashes with a project template of the same name cannot replace it; one u for a group insert (test); AC7 test plays or renders, not only opens; the old group/ and fx/ user folders show as (no kind): tell the user in the docs; a rack inserted in another project keeps key=@ side-chain lines and the instrument line (check the message); templates.tl M.entry has two doc comments; template_keys.tl shown copies util.tilde.
<!-- SECTION:NOTES:END -->

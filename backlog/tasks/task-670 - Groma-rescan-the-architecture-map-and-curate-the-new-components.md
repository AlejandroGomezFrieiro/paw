---
id: TASK-670
title: 'Groma: rescan the architecture map and curate the new components'
status: To Do
assignee: []
created_date: '2026-12-06T15:28:00Z'
updated_date: '2026-12-22T07:18:00Z'
labels:
  - agent:worker
milestone: m-22
dependencies: []
priority: low
ordinal: 938000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The map in groma/ was last scanned on 2026-11-24. A groma scan on 2026-12-06 would create 341 components (230 under systems/paw/components, 106 under paw-kernel/components) and change 190 pages, among them shada.md and lsp-init.md, which still name paw.cursor.changed (removed by TASK-637). Follow groma agent-instructions (inspect, then the structure guide's curation and rescan checks). Owner 2026-12-06: delayed for now; do not start until the owner says.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 groma scan reports no stale reference to code that is gone
- [ ] #2 Each new component has a place in a container and a description, or is merged into an existing one
- [ ] #3 groma lint passes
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

---
id: TASK-105
title: 'API: lock file and version check before the first release'
status: To Do
assignee: []
created_date: '2026-11-22T10:39:00Z'
updated_date: '2026-12-17T07:41:00Z'
labels:
  - extensions
  - release
  - blocked-by-plan
  - agent:builder
milestone: m-24
dependencies:
  - TASK-132
  - TASK-227.1
  - TASK-232.1
  - TASK-234.2
  - TASK-235
  - TASK-236
  - TASK-237.1
  - TASK-238
  - TASK-239
  - TASK-853
  - TASK-862
  - TASK-863
  - TASK-864
  - TASK-865
  - TASK-206.11
priority: low
ordinal: 626000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Goal: before the first tagged release, a lock file of the API makes each change of paw.api and the paw modules visible and ties it to API_VERSION. Finding E5 (F12) of the architecture review (backlog/docs/designs/architecture-review.md). Not before: the owner wants no compatibility before a release.

Today: API_VERSION is "1.0.0" (crates/paw-core/src/api/mod.rs:208) and did not change since commit b129ebce, while api/ had 15 commits in November 2026.

Change: tools/apidoc.lua writes api.lock (each function of paw.api and paw.* with its Teal type); the apidoc check fails when the lock changes and the version does not (removal or change: major; addition: minor). :help shows the version that added a function.

Read first: the review, E5; tools/apidoc.lua; docs/reference/extensions.md (Manifests and versions).
Size: S. Do it at the release check (TASK-42).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 apidoc writes api.lock; apidoc check fails when the lock and API_VERSION disagree
- [ ] #2 docs/reference/extensions.md says how the version moves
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
Board review 2026-11-23: moved from m-10 to m-6 (quality and release readiness). The ticket says: do it at the release check, not before (no compatibility before a release). In m-10 it kept the milestone open and so blocked TASK-206. It needs the @internal tag of TASK-132 first, so that the lock lists only the public API.

PO 2026-11-23 (cleanup for plan V2, architecture-plan.md): Part of LOCK: the API lock comes after the V2 bundles, because paw.kinds, paw.chain, paw.parts, paw.lanes, paw.editor, paw.templates, paw.render and paw.bakes are new (architecture-plan.md V2.14). Unblocked by: the V2 bundles (LOCK last).

PO 2026-11-24: roadmap lists the API lock under LOCK. It must not start before all other bundles land. Close m-6 without it only if the owner moves it to m-10.

Before the lock: decide the status of paw.dsp, paw.lsp.*, paw.util, paw.xml, paw.zip, paw.midifile, paw.formats, paw.markers (goes with marks, TASK-436.2) and paw.events.kernel. Bundled extensions require them, and they are untagged. Put each on the paw global and document it, or make it internal and give the extensions a public form. paw.remote stays public until a public form to add methods exists (protocol.md documents methods).

2026-11-30: moved from m-10 to m-18 for planning (owner agreed): long-horizon, nothing in m-15, m-16 or m-17 waits on it.

2026-12-01: moved to m-10. The roadmap puts this bundle before LOCK, and the rework (m-10, m-16, m-17) ends at LOCK; the owner agreed to move the LOCK tickets into a focus milestone.

Milestone moved from m-10 to m-24: the title says the lock file is needed before the first release, so it gates the release. The owner can move it to m-18 if the lock may wait.

12-15 PO: runs after TASK-95.3 (m-22) and before TASK-42. Size S.

PO 2026-12-16: the API lock comes after m-27 (owner 2026-12-15). Dependencies added: the tickets of m-27 may add paw.* functions, options and lane targets, and the lock must see them.

Orchestrator 2026-12-16: after the untangle run (206.1-206.11), which changes paw.api; the lock goes in at the release check as its description says.

PO 2026-12-17: dependencies now name all of m-27 (862 to 865) and the last untangle part (206.11), as the notes of 12-16 say. The lock is the last item before the release check.
<!-- SECTION:NOTES:END -->

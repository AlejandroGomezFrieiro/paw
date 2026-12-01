---
id: TASK-545
title: Generated API files are built, not committed
status: Done
assignee: []
created_date: '2026-12-01T11:06:00Z'
updated_date: '2026-12-01T19:01:00Z'
labels:
  - agent:builder
  - architecture
  - tooling
milestone: m-21
dependencies: []
priority: high
ordinal: 813000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
tools/apidoc.lua writes docs/reference/api.md, runtime/types/paw.lua (15k lines), runtime/types/paw.d.tl, runtime/types/paw/api.d.tl, crates/paw-mcp/src/api_schema.json and a generated block inside runtime/lua/paw/types.tl. All are committed, so every branch that touches a paw.* function rewrites them: 327 commits touched paw.lua since 2026-11-15 and 74 commits only regenerate. Make the doc comments the only source that people edit. Build the outputs into an ignored folder from the dev shell and the test tools, so that a fresh clone with nix develop has them at once (LuaLS, tl check, paw-mcp). Decide the build order of paw-mcp's embedded schema (the generator runs paw). Decide whether api.md stays committed for readers on the forge; if it stays, only the merge writes it. Move the generated block of types.tl to its own generated file.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 No generated file except (if decided) docs/reference/api.md is tracked by git; .gitignore covers the outputs
- [ ] #2 A fresh clone with nix develop has the outputs before the first test, LuaLS and tl check; paw-mcp builds in a clean nix build
- [ ] #3 apidoc check still fails when a doc comment and the outputs disagree, and nix flake check runs it
- [ ] #4 types.tl holds only hand-written code; its generated part is a generated file
- [ ] #5 Docs and skills that tell people to commit regenerated files are updated (search README.md, AGENTS.md, docs/, .claude/skills); changes needed in .orchestrator/merge-check.sh (local) are listed for the orchestrator
- [ ] #6 A proposed ADR records the decision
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
2026-12-01: started (m-21 cleanup, owner: clean coupling before more feature work).

2026-12-01: reported. api.md and the LuaLS meta file (now runtime/meta/paw.lua) leave git; the declarations a build reads stay (build.rs type-checks runtime/types before a paw exists): ADR 0115 proposed. Orchestrator decisions: accept the kept declarations; accept that api.md is not on the forge (help, website, dev shell have it). Review running.

2026-12-01: review: merge. One fix asked before it: env.sh api_products failure must not leave stale products. Skill edits wait for the owner.

2026-12-01: fix 46f83f1 (a failed apidoc run stops paw_ready and leaves no stale product). Merge queued after 544.

2026-12-01: main merged in (5d70797): lint runner edits moved to tools/lint/part.lua; checks pass. Merge queued after 546.

On main in merge 4386fed86c521 (2026-12-01), set Done by tools/board-sync.sh.

On main in merge 4386fed86c52.
<!-- SECTION:NOTES:END -->

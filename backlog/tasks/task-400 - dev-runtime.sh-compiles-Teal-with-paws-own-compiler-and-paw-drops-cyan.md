---
id: TASK-400
title: dev-runtime.sh compiles Teal with paw's own compiler, and paw drops cyan
status: Done
assignee: []
created_date: '2026-11-26T21:24:00Z'
updated_date: '2026-11-26T21:46:00Z'
labels:
  - teal
  - tooling
  - agent:worker
milestone: m-6
dependencies: []
references:
  - tools/dev-runtime.sh
  - crates/paw-core/build.rs
  - nix/lua-tools.nix
  - tools/tlcheck.sh
priority: low
ordinal: 469000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
tools/dev-runtime.sh runs `cyan gen` to make the Lua of a checkout for the tests (tests/tools/env.sh). It is the last job of cyan in paw: tools/tlcheck.sh checks with paw.lang.check. cyan 0.4.1 has a fault (it stops reporting after the first file with an error) that paw patches in nix/lua-tools.nix, and the cyan maintainer accepts no code that an LLM wrote, so paw cannot send the fix upstream.

Compile with the Teal compiler that the runtime contains (runtime/lua/tl.lua), with the same options as crates/paw-core/build.rs (Lua 5.1, no compat code, the declarations of runtime/types and paw.d.tl). Then the dev runtime and the built runtime come from one compiler. Use paw itself (`paw --clean --no-plugins -l`, as tools/tlcheck.sh does) or LuaJIT, whichever needs no build of the checkout. Remove cyan from the dev shell, nix/lua-tools.nix and the docs.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 tools/dev-runtime.sh makes the Lua with runtime/lua/tl.lua, and reports every file with an error, not only the first
- [ ] #2 The Lua that it makes is the same as the Lua that build.rs puts in the binary, for each module (a test compares them)
- [ ] #3 cyan is not in flake.nix, nix/lua-tools.nix or the dev shell; tests/tools/env.sh and the suite still pass
- [ ] #4 docs/explanation/about-teal.md, docs/reference/source-tree.md, tlconfig.lua, tools/fmtcheck.sh and the teal skill no longer name cyan as a tool of paw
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
Started 2026-11-26: branch drop-cyan, base c5023250.

On main in merge de142238 (2026-11-26), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

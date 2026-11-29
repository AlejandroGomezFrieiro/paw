---
id: TASK-399
title: >-
  Evaluate Nupp as a replacement for Teal, or as a second typed language next to
  it
status: To Do
assignee: []
created_date: '2026-11-26T21:13:00Z'
updated_date: '2026-11-29T17:45:00Z'
labels:
  - evaluation
  - teal
  - tooling
  - agent:builder
milestone: m-7
dependencies: []
references:
  - https://github.com/nupp-lang/nupp
  - docs/explanation/about-teal.md
  - tools/tlcheck.sh
  - nix/lua-tools.nix
priority: low
ordinal: 699000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The owner asks for an evaluation of Nupp (https://github.com/nupp-lang/nupp): a typed language for LuaJIT. Compare it with Teal, the typed language of paw today (AGENTS.md rule 8, docs/explanation/about-teal.md). Nupp has records, structs as FFI cdata, interfaces, unions, generics, ownership and lifetimes for C pointers, comptime, @aot to C, Wasm and SIMD, and one tool for check, build, test, format and editor services. It can load plain .lua modules through the same resolver, and it can output portable Lua 5.1.

Facts on 2026-11-26: the project started on 2026-08-07, it has 7 stars, and the GitHub API reports no license. Its installation guide lists macOS and Windows packages and Linux archives. No Nix package is known.

Questions to answer:
1. License: can paw use it and redistribute its output and runtime? Without a license, the answer is no; ask upstream.
2. Fit: does its output run in paw's LuaJIT 2.1 runtime, with paw's FFI code (dsp.lua) and the paw API declarations (runtime/types, the generated .d.tl)? Can Nupp read Teal declarations, or must paw generate a second form?
3. Real-time: does @aot or the FFI struct form help Lua devices on the audio path, or does it allocate?
4. Tooling: check speed on the whole runtime against tools/tlcheck.sh (cyan), editor server, formatter, the comment and lint hooks, Nix packaging from source with no network.
5. Risk: maturity, bus factor, release rhythm, breaking changes, and the cost to move back.
6. Options: (a) stay on Teal, (b) Nupp for new code next to Teal, (c) move all Teal to Nupp, (d) Nupp only for a narrow job such as Lua devices or the web build. For each option, give the cost and what it changes in AGENTS.md, the teal skill and the docs.

Method: a spike in a scratch folder, not in the runtime. Port one small Teal module of the runtime and one Lua device, and measure them. Read upstream code and docs, not only the README. A change of the typed language is a design change: propose an ADR, and the owner accepts it.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A written evaluation in backlog/docs/designs/ answers questions 1 to 6 with evidence (commands, numbers, links)
- [ ] #2 A spike ports one small Teal module and one Lua device to Nupp, and reports whether they run in paw's LuaJIT, check speed, and allocation on the audio path
- [ ] #3 The license question has a clear answer, or an upstream question is open and linked
- [ ] #4 A recommendation, and a proposed ADR if the recommendation changes rule 8 of AGENTS.md; nothing in runtime/ or extensions/ changes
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

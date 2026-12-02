---
id: TASK-601
title: 'Build stamp: a regenerated MCP schema leaves paw.stamp stale'
status: Done
assignee: []
created_date: '2026-12-02T09:14:00Z'
updated_date: '2026-12-02T09:19:00Z'
labels:
  - agent:worker
  - tests
  - tooling
milestone: m-6
dependencies: []
priority: high
ordinal: 869000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
tools/stamp.sh hashes all of crates/, so the generated crates/paw-mcp/src/api_schema.json is part of the 'rust' hash of the paw binary. When the merge check regenerates it (tools/apidoc.lua), the hash changes, but cargo does not relink paw (it does not include that file), and tools/bin/cargo writes paw.stamp only when the binary's mtime changed. Then env.sh refuses the binary ('was not built from the Rust sources'), and regen, apidoc, render-gate, tlcheck and the suite fail in .orchestrator merge checks until a second run. Seen at the merges of TASK-588 and TASK-589 on 2026-12-02. Fix: leave the generated api_schema.json out of the rust hash (it is not an input of the paw binary), or stamp after a successful build of the workspace even when paw did not relink. A test of stamp.sh if it can be sealed.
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
2026-12-02: worker spawned.

2026-12-02: done on branch task-601-build-stamp-mcp-schema (b3742ae): stamp.sh leaves crates/paw-mcp/src/api_schema.json out of the rust hash; two sealed checks in tests/tools/devtools-test.sh. Report without skills (a shell change): accepted. Merge after TASK-589.

On main in merge abb9e991368ce (2026-12-02), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

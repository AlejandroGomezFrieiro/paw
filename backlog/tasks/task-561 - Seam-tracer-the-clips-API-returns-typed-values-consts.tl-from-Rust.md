---
id: TASK-561
title: 'Seam tracer: the clips API returns typed values; consts.tl from Rust'
status: Done
assignee: []
created_date: '2026-12-01T17:00:00Z'
updated_date: '2026-12-01T20:27:00Z'
labels:
  - agent:builder
  - architecture
milestone: m-22
dependencies: []
priority: high
ordinal: 829000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
ADR 0118 (architecture/decisions/0118-rust-is-the-source-of-the-seam.md), decisions 3 to 6. In api/clips.rs (78 functions): each function returns a typed Rust value (Serialize + JsonSchema) and takes typed table arguments; the define! macro converts and gives apidoc the result type; // @return comments and to_lua calls go; plain comments become /// doc comments. apidoc writes the Teal records of these types; the matching hand records leave runtime/lua/paw/types.tl. New generated runtime/lua/paw/types/consts.tl (kept in git) with TPQ, the twelve pitch names and the stream kinds; timegrid.tl, music.tl and kinds.tl import it. The clip note tables stay hand-built only with a divan or bench/ number beside them. Report the macro shape and the generator gaps for the other areas.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 api/clips.rs has no // @return and no to_lua of an untyped value
- [ ] #2 consts.tl is generated and the Teal copies of TPQ, pitch names and stream kinds are gone
- [ ] #3 apidoc check, tlcheck and the full suite pass; bench of the note tables recorded
- [ ] #4 The report names the macro, its generator support and the rules for the other areas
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
2026-12-01: done on branch task-561-seam-tracer (a6a676f, 02eedfe): clips.rs typed through functions!, consts.tl from Rust, 20 records left types.tl, note tables on serde (bench at parity, bench/RESULTS.md). Gaps for 562 in the report part 9. Review running.

On main in merge b4a92711f5738 (2026-12-01), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

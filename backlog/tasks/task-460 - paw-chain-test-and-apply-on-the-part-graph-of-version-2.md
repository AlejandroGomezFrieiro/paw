---
id: TASK-460
title: paw chain test and apply on the part graph of version 2
status: Done
assignee: []
created_date: '2026-11-29T23:18:00Z'
updated_date: '2026-11-30T22:42:00Z'
labels:
  - agent:builder
  - follow-up
milestone: m-16
dependencies:
  - TASK-312.5
ordinal: 724000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
After MX-5: paw chain test and apply read and write the part graph of version 2 (devices.chain as the truth), not the head strip of today. Follow-up of TASK-287. Milestone m-16.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 paw chain test reads the part graph of version 2 (devices.chain as the truth, chain text 2) and checks each node and wire, with the lints of TASK-287. Evidence: a command line test on a project folder written by MX-5, and an error case with line and code
- [ ] #2 paw chain apply writes a part graph from text as one change and refuses a text with an error, with no change on disk. Evidence: a test of the refusal that compares the folder bytes before and after
- [ ] #3 The pages of the chain tools (docs/how-to and docs/reference) and the --help text name the version-2 form. The stale-docs search is in the report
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
2026-11-30 PO: the dependency was TASK-312.3, but the description says after MX-5 (the text of the part graph). It is now TASK-312.5.

2026-11-30: builder started (slot of the TASK-500 design).

2026-11-30: reported; ADR 0099 proposed. Decided: version 1 texts keep working; the stale guard of version 2 is an m-16 bug ticket; the MCP tools follow in m-18. In review.

2026-11-30: review: fix first (a throwing extension lint gives a traceback in check and test); version and split tests; doc sentence on open projects. The lock goes to TASK-519. Sent back.

2026-11-30: review fixes done. Merges after PR8 and TASK-446.

On main in merge 2545fe4293aa (2026-12-01), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

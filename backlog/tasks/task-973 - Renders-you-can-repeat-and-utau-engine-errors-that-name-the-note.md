---
id: TASK-973
title: Renders you can repeat, and utau engine errors that name the note
status: Done
assignee: []
created_date: '2026-12-21T03:27:00Z'
updated_date: '2026-12-22T10:27:00Z'
labels:
  - agent:builder
  - render
  - utau
  - bug
milestone: m-25
dependencies:
  - TASK-942
priority: high
ordinal: 1245000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
What TASK-965 left. Area: the render settle and the utau engine (extensions/utau and its C# engine), the export of subprojects.
1. Repeatable renders. Two renders of one song with no edit give different files. The journal shows 'still busy' for Ugritone Drums and the sampler in the same renders. A device that is not ready at the settle time is the likely cause. Find the cause, make the render wait for it or name it, and add a test with a stub device that is busy at the first settle.
2. The engine errors of utau name the note, the bar, the lyric and the alias. The C# engine must send them in its error message, and the Lua side must show them in the problems list and in the message of the render.
3. The root cause of the utau engine stall (rendering N pending, the log of the engine stops). Today paw restarts the engine at most once in 5 minutes. Find why the engine stops, and fix it, or write why it cannot be fixed and what paw shows.
4. A stopped clip job sends an event, so a waiting render does not wait for ever (TASK-942 is in this bundle).
5. A subproject block of an export renders through the batch of ADR 0228, not in the foreground one at a time. The reason of an interop loss is the short reason of its group, not 'Guitar: VST3: X (Vendor): Plugins not installed here'.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Two renders of one song with no edit give the same file, or the plugin that plays at random is named in the plan; a test with a busy device shows it
- [ ] #2 An engine error of utau names the note, the bar, the lyric and the alias, in :copen and in the message of the render; a test with a fake engine answer shows it
- [ ] #3 The stall of the engine has a cause that a test shows, or the ticket says why the cause is out of reach and what the user sees
- [ ] #4 A stopped clip job sends an event, and a render that waits for it ends with a message (TASK-942)
- [ ] #5 A subproject block of an export renders in the batch, and the loss reasons of interop groups are short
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
2026-12-22, decided: an export that needs a phrase that failed to sing stops, and missing=skip goes on.

2026-12-22: on main with waves 6 and 7 (merge checks, the Nix check and the sampler plugin tests passed).
<!-- SECTION:NOTES:END -->

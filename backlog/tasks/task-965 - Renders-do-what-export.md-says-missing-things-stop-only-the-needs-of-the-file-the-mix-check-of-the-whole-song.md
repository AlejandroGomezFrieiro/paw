---
id: TASK-965
title: >-
  Renders do what export.md says: missing things stop, only the needs of the
  file, the mix check of the whole song
status: Done
assignee: []
created_date: '2026-12-20T18:45:00Z'
updated_date: '2026-12-21T03:28:00Z'
labels:
  - agent:builder
  - render
  - ux
milestone: m-25
dependencies: []
priority: high
ordinal: 1237000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Fixes of the fourth review (review-4, section 4; the problem number in brackets). The theme: a render does what export.md says, and waits only for what it needs.
1. [R4-5] A plugin that does not load and a sound file that is missing stop an export before it writes a file, as docs/reference/export.md says. `missing=skip` renders without them and names each one in the message and in the quickfix list. Find why the render needs of ADR 0229 did not see them (a device that failed, a part with offline clips), and fix the cause. Test both, with and without missing=skip.
2. [R4-3] A render waits only for the needs of the parts and the time that go into the file (`:t49 89,100export` waits for part 49 only). A provider of sound that makes no progress is a stalled provider: the wait message names the remedy that the provider gives (for utau: `:utau.restart`), and the utau extension restarts a stalled engine one time by itself and says so. Find why the utau engine stalled after a section move (`rendering 34 pending`, the log of the engine stops) and fix the cause. The handler of `clip.changed` that ran for more than 2 s on `\S&` is fast.
3. [R4-7] The mix check measures the whole song (it stopped at 240 s of 325 s; find why). While it measures, the status line says how far it is. When it ends, its result shows as a message on the screen, not only in :messages.
4. [R4-10] A frozen part whose file is stale is named in the export plan and in the message of silent parts: "Str Pad is frozen and its file is stale: :freeze renders it again, :unfreeze plays the clips". It never says "plays clips and is silent" for a stale freeze.
5. [R4-13] utau: lyrics in another language than the phonemizer of the part (Spanish lines on an English part) give one warning for each part, with the command that sets the phonemizer of the notes.
6. TASK-958 is in this bundle: each writer lists what it leaves out in the quickfix list (paw.formats.Loss, step 11 of backlog/docs/designs/silent-renders.md, ADR 0229).
Area: render needs and export (session render code, export.tl), mixdiag, the freeze messages of an export, extensions/utau (engine supervision, its clip.changed handler, the language check), the format writers.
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
On main in merge 1528edfd6ca6f8 (2026-12-21), set Done by tools/board-sync.sh.

Follow-ups: TASK-973 (repeatable renders, utau engine errors and stall). GIFs: TASK-975.
<!-- SECTION:NOTES:END -->

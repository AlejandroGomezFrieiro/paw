---
id: TASK-684
title: >-
  The second-value keys [ and ] wait or act at once when a longer binding such
  as ]g exists
status: Done
assignee: []
created_date: '2026-12-07T03:42:00Z'
updated_date: '2026-12-07T11:11:00Z'
labels:
  - agent:builder
milestone: m-23
dependencies: []
ordinal: 952000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the review of the Rust operators: in the arrange view ]z ran the eager ] (pan, second value) and then took it back with an undo when z came, which makes an edit and its undo for a key that only changes the view. The Vim rule (] waits timeoutlen when a longer binding exists) was tried, but ]g, ]q and ]l are global, so every [ and ] would wait 800 ms in every view, and [ ] are the second-value keys of the key rule. Owner question: which design? Options: (a) eager ] with a preview that is not an edit until the next key or the timeout ends (no undo step, no change events if dropped); (b) the Vim wait with a short timeout for [ ] only; (c) move ]g ]q ]l to other keys so [ ] never wait; (d) keep today's eager run and take-back, but with no change events.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The owner's choice is recorded in the ticket and an ADR
- [ ] #2 A real-key test: ] alone changes the second value with no wait; ]g (or its new key) still works; ]z with no listener gives 0 change events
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
Owner delegated the choice 12-07; decision (orchestrator): option (c). The key rule owns [ and ]: in every view they act at once and never wait, and there is no take-back undo. The global jumps ]g [g ]q [q ]l [l move under the leader by noun (leader-keys rule: <leader>g git, <leader>q quickfix, <leader>l lsp/location), next/previous as the verb; the builder picks the exact keys, checks for clashes in defaults/keys.lua and the extensions, and updates key-rule.md and every page and lesson that names the old keys. A view may still bind [x/]x where [ ] has no value in that view, but no global binding may start with [ or ]. Why: (b) makes every value nudge wait and breaks fast keys and repeats like ]]]]; (a) and (d) keep an edit or a preview for a key that may only move the view, and add state; (c) is the simplest rule a user can learn. The builder writes the ADR (proposed) and a real-key test: ] alone changes the second value at once, the new jump keys work, ]z gives 0 change events and no undo step.

Correction to the decision note: ]g [g are the grid size (defaults/keys.lua:332, and the drums extension), not git; ]q is the quickfix list (projdiff, the tutor lesson ranges), ]l the location list. The rule stays: no global binding starts with [ or ]. The grid size gets a key that is not [ ] (for example under <leader>, or a :grid command with counts); the builder chooses, keeps it one keystroke-cheap, and updates drums, projdiff, the tutor lessons your_own and ranges, and their READMEs.

12-07 design detail (orchestrator): the eager [ ] reaches every view-local [x/]x too (about 25 pairs). Decided: one family in every view, )x next and (x previous for lists (scopes, takes, clips, quickfix, location, marks, sections...), ( ) alone unbound; grid z] coarser, z[ finer; the score phrase motion to )f (f. No aliases. AGENTS.md key rule and key-rule.md get one sentence.

12-07: built (5 commits, ADR 0144 proposed; full suite 221/221); under review. GIFs to remake after merge: tui-pickers, tui-tour, utau tui-utau-editor, notation tui-score + gui-score pictures, projdiff tui-projdiff, sections tui-sections.

12-07: review round done (79b5c87): stale hints fixed; new lint listkeys guards key text. Ready to merge.

On main in merge dca7d4acd881d (2026-12-07), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

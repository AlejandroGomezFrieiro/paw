---
id: TASK-658
title: >-
  paw-mcp serves paw's skills over MCP (io.modelcontextprotocol/skills), so an
  agent controls paw with no external skill
status: Done
assignee: []
created_date: '2026-12-06T10:22:00Z'
updated_date: '2026-12-06T15:16:00Z'
labels:
  - agent:builder
milestone: m-6
dependencies: []
priority: high
ordinal: 926000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Owner 2026-12-06: serve the paw skills through the MCP server itself, so that an agent that connects to paw-mcp can control paw well without installing outside skills. Spec: https://github.com/modelcontextprotocol/ext-skills (specification/beta/skills.mdx; extension io.modelcontextprotocol/skills, Beta, base protocol 2026-07-28). Server side: declare extensions.io.modelcontextprotocol/skills (directoryRead true or false) with resources; implement skills/list and skills/get (Skill = uri, frontmatter, resources [{uri, digest sha256:..., size}], ttlMs, cacheScope); serve files as skill://<path>/<file> through resources/read; limits 512 files and 16 MiB per skill; the spec has no list_changed. The extension needs the 2026-07-28 lifecycle (server/discover, per-request _meta): paw-mcp speaks 2025-11-25 today. Owner 2026-12-06: no compatibility with 2025-11-25 clients; paw-mcp speaks the newest protocol only (2026-07-28: server/discover, per-request _meta, the modern lifecycle). Check what rmcp 3.11 gives; if it lacks the 2026-07-28 lifecycle, upgrade rmcp or implement the needed parts, and say which in the design.

Design first (in the report, ADR if it changes a contract): (1) which skills: user-facing skills for driving paw, not the developer skills of .claude/skills. Candidates: driving a session (the conventions now in schema::INSTRUCTIONS, ids, undo, listening and meters), writing music (clips, notes, chords, the harmony reading), the chain language and devices, mixing with paw's meters, writing a user extension. (2) Where they live and who owns them: a skills folder in the runtime for core skills, and an extension may ship its own (generic core, AGENTS.md point 5), served like the manual pages; external text, so plain-writing and Vale. (3) instructions stay short and point at the skill URIs. (4) Tests keep the skills true: each tool, command or key a skill names exists (a check like the docs checks).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 skills/list and skills/get answer per the spec, with digests and sizes that match resources/read (a protocol test of paw-mcp)
- [ ] #2 At least the core skill for driving a session and one for writing music are served; an extension that ships a skill folder adds a skill, and its unload removes it
- [ ] #3 A check fails when a skill names a tool, command or key that does not exist
- [ ] #4 paw-mcp speaks 2026-07-28 only and refuses older versions with a clear error; mcpscore runs against it (a modern-lifecycle audit) and the gate is set to the new score, with each lost point explained in the report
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
Related: TASK-657 (resources.listChanged when extensions load) - an extension that adds a skill also changes the resource list. The skills extension spec has no list_changed of its own.

12-06 owner: be state of the art: no 2025-11-25 client compatibility.

On main in merge eb4084fe5fe66 (2026-12-06), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->

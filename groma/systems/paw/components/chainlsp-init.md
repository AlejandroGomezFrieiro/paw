---
type: C4 Component
title: Init
status: stable
groma:
  id: chainlsp-init
  parent: paw
  code:
    - scanner: teal
      file: extensions/chainlsp/init.tl
    - scanner: teal
      file: extensions/chainlsp/lua/chainlsp/init.tl
    - scanner: teal
      file: extensions/chainlsp/manifest.lua
      symbol: chainlsp
---

## Derived relationships

| Source | Target | Description | Technology |
| --- | --- | --- | --- |
| [extensions/chainlsp/init.tl](../../../../extensions/chainlsp/init.tl) | [runtime/lua/paw/command.tl](../../../../runtime/lua/paw/command.tl) | Invokes supplied callback: paw.command | teal |
| [extensions/chainlsp/init.tl](../../../../extensions/chainlsp/init.tl) | [runtime/lua/paw/events.tl](../../../../runtime/lua/paw/events.tl) | Invokes supplied callback: paw.events.on | teal |
| [extensions/chainlsp/init.tl](../../../../extensions/chainlsp/init.tl) | [runtime/lua/paw/lsp/init.tl](../../../../runtime/lua/paw/lsp/init.tl) | Invokes supplied callback: paw.lsp.schedule | teal |
| [extensions/chainlsp/init.tl](../../../../extensions/chainlsp/init.tl) | [runtime/lua/paw/options.tl](../../../../runtime/lua/paw/options.tl) | Invokes supplied callback: paw.options.define | teal |
| [extensions/chainlsp/init.tl](../../../../extensions/chainlsp/init.tl) | [runtime/lua/paw/textbuf.tl](../../../../runtime/lua/paw/textbuf.tl) | Invokes supplied callback: paw.textbuf.changed | teal |
| [extensions/chainlsp/init.tl](../../../../extensions/chainlsp/init.tl) | [runtime/lua/paw/ui.tl](../../../../runtime/lua/paw/ui.tl) | Invokes supplied callback: paw.ui.page | teal |
| [extensions/chainlsp/lua/chainlsp/init.tl](../../../../extensions/chainlsp/lua/chainlsp/init.tl) | [crates/paw-core/src/api/chain.rs](../../../../crates/paw-core/src/api/chain.rs) | Invokes supplied callbacks: paw.api.part_graph_context, paw.api.part_graph_text | teal |
| [extensions/chainlsp/lua/chainlsp/init.tl](../../../../extensions/chainlsp/lua/chainlsp/init.tl) | [crates/paw-core/src/api/formats.rs](../../../../crates/paw-core/src/api/formats.rs) | Invokes supplied callback: paw.api.json_decode | teal |
| [extensions/chainlsp/lua/chainlsp/init.tl](../../../../extensions/chainlsp/lua/chainlsp/init.tl) | [crates/paw-core/src/api/mod.rs](../../../../crates/paw-core/src/api/mod.rs) | Invokes supplied callbacks: paw.api.chain_schema, paw.api.project_get | teal |
| [extensions/chainlsp/lua/chainlsp/init.tl](../../../../extensions/chainlsp/lua/chainlsp/init.tl) | [crates/paw-core/src/api/system.rs](../../../../crates/paw-core/src/api/system.rs) | Invokes supplied callbacks: paw.api.fs_exists, paw.api.read_dir, paw.api.which | teal |
| [extensions/chainlsp/lua/chainlsp/init.tl](../../../../extensions/chainlsp/lua/chainlsp/init.tl) | [crates/paw-core/src/fs_api.rs](../../../../crates/paw-core/src/fs_api.rs) | Invokes supplied callback: paw.api.fs_stat | teal |
| [extensions/chainlsp/lua/chainlsp/init.tl](../../../../extensions/chainlsp/lua/chainlsp/init.tl) | [runtime/lua/paw/address.tl](../../../../runtime/lua/paw/address.tl) | Invokes supplied callback: paw.address.scheme | teal |
| [extensions/chainlsp/lua/chainlsp/init.tl](../../../../extensions/chainlsp/lua/chainlsp/init.tl) | [runtime/lua/paw/fs.tl](../../../../runtime/lua/paw/fs.tl) | Invokes supplied callback: paw.fs.read | teal |
| [extensions/chainlsp/lua/chainlsp/init.tl](../../../../extensions/chainlsp/lua/chainlsp/init.tl) | [runtime/lua/paw/graph_text.tl](../../../../runtime/lua/paw/graph_text.tl) | Invokes supplied callback: require("paw.graph_text") | teal |
| [extensions/chainlsp/lua/chainlsp/init.tl](../../../../extensions/chainlsp/lua/chainlsp/init.tl) | [runtime/lua/paw/layout.tl](../../../../runtime/lua/paw/layout.tl) | Invokes supplied callback: paw.layout.buffers | teal |
| [extensions/chainlsp/lua/chainlsp/init.tl](../../../../extensions/chainlsp/lua/chainlsp/init.tl) | [runtime/lua/paw/lsp/init.tl](../../../../runtime/lua/paw/lsp/init.tl) | Invokes supplied callbacks: paw.lsp.adapter, paw.lsp.config, paw.lsp.enable, paw.lsp.info_lines, paw.lsp.notify, paw.lsp.subject, paw.lsp.sync | teal |
| [extensions/chainlsp/lua/chainlsp/init.tl](../../../../extensions/chainlsp/lua/chainlsp/init.tl) | [runtime/lua/paw/lsp/standard.tl](../../../../runtime/lua/paw/lsp/standard.tl) | Invokes supplied callbacks: paw.lsp.standard.handlers, require("paw.lsp.standard") | teal |
| [extensions/chainlsp/lua/chainlsp/init.tl](../../../../extensions/chainlsp/lua/chainlsp/init.tl) | [runtime/lua/paw/messages.tl](../../../../runtime/lua/paw/messages.tl) | Invokes supplied callback: paw.messages.notify | teal |
| [extensions/chainlsp/lua/chainlsp/init.tl](../../../../extensions/chainlsp/lua/chainlsp/init.tl) | [runtime/lua/paw/options.tl](../../../../runtime/lua/paw/options.tl) | Invokes supplied callback: paw.options.define | teal |
| [extensions/chainlsp/lua/chainlsp/init.tl](../../../../extensions/chainlsp/lua/chainlsp/init.tl) | [runtime/lua/paw/textbuf.tl](../../../../runtime/lua/paw/textbuf.tl) | Invokes supplied callbacks: paw.textbuf.kind_of, paw.textbuf.lines | teal |
| [extensions/chainlsp/manifest.lua](../../../../extensions/chainlsp/manifest.lua) | [runtime/lua/paw/init.lua](../../../../runtime/lua/paw/init.lua) | Invokes supplied callback: requires paw ^1.0 | teal |

#!/bin/sh
# The crates that build for WebAssembly (wasm32-unknown-unknown), checked
# without a link and without the network (`--locked`, `--offline`):
#
# - paw-scene, with and without its JSON Schemas: a WebAssembly extension
#   makes and reads the values of the view contract with the types of the
#   kernel.
# - paw-model: the project and its edits, with no Lua, no audio, no thread
#   and no call to the operating system, so that a frontend or an extension
#   in WebAssembly can hold and edit a project.
#
# The dev shell and the check `wasm` of `nix flake check` run this script.
#
#   tools/wasmcheck.sh
cd "$(dirname "$0")/.." || exit 1
set -e
cargo check --locked --offline -p paw-scene --target wasm32-unknown-unknown
cargo check --locked --offline -p paw-scene --target wasm32-unknown-unknown --features schemars
cargo check --locked --offline -p paw-model --target wasm32-unknown-unknown

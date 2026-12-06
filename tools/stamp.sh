#!/bin/sh
# Prints the hash of the sources of a paw binary in ROOT (default: this
# checkout), with uncommitted changes: a line "rust <hash>", a line
# "runtime <hash>" for the Lua that the build compiles in, and a line
# "apidoc <hash>" for tools/apidoc.lua, which makes the API reference.
#
# The rust hash leaves out crates/paw-mcp/src/api_schema.json. The apidoc
# run writes it from the Rust types, so it changes only after a Rust
# change that the hash already sees, or when a stale copy is made again.
# Cargo does not link it into paw, so a new copy must not make the stamp
# of a built paw stale.
#
#   tools/stamp.sh [ROOT]
#
# The hash is the same in each locale: the list of files is sorted in the
# C locale, so a run of tests/tools/env.sh (LC_ALL=C.UTF-8) and a build in
# the shell of a person (tools/bin/cargo) give the same stamp.
export LC_ALL=C
root=${1:-$(cd "$(dirname "$0")/.." && pwd)}
cd "$root" && git rev-parse --show-toplevel > /dev/null || exit 1
hash_of() {
  git ls-files -d -- "$@" > "$tmp.gone"
  git ls-files -co --exclude-standard -- "$@" | sort -u | grep -vxF -f "$tmp.gone" > "$tmp.files"
  git hash-object --stdin-paths < "$tmp.files" | paste "$tmp.files" - | sha256sum | cut -c1-16
}
tmp=$(mktemp) || exit 1
trap 'rm -f "$tmp" "$tmp.gone" "$tmp.files"' EXIT
echo "rust $(hash_of Cargo.toml Cargo.lock .cargo crates ":(exclude)crates/paw-mcp/src/api_schema.json")"
echo "runtime $(hash_of runtime tlconfig.lua)"
echo "apidoc $(hash_of tools/apidoc.lua tools/apidoc)"

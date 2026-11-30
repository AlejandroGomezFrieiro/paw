#!/bin/sh
# The check of the chain grammar, in the dev shell and in `nix flake check`
# (check `tree-sitter-chain`):
#
# - It generates the parser from grammar.js. Git does not keep src/.
# - It runs the corpus tests and the highlight tests of test/.
# - It parses each chain block of the reference page, so a new example on
#   that page that the grammar cannot read fails here.
#
#   tools/tree-sitter-chain/check.sh [reference-page]
set -eu
here=$(cd "$(dirname "$0")" && pwd)
page=${1:-$here/../../docs/reference/chain-language.md}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
export XDG_CACHE_HOME=${XDG_CACHE_HOME:-$work/cache}
export HOME=${HOME:-$work}
mkdir -p "$XDG_CACHE_HOME/tree-sitter/lib"
cd "$here"
tree-sitter generate
tree-sitter test
awk -v dir="$work" '
  /^```chain$/ { n++; file = sprintf("%s/block-%02d.chain", dir, n); open = 1; next }
  /^```/ { open = 0; next }
  open { print > file }
' "$page"
ls "$work"/block-*.chain > "$work/paths"
tree-sitter parse --grammar-path . --quiet --paths "$work/paths"
echo "tree-sitter-chain: $(wc -l < "$work/paths") blocks of the reference page parse"

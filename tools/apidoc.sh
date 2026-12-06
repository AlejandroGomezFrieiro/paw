#!/bin/sh
# Makes the files of tools/apidoc.lua that git does not keep, the API
# reference (docs/reference/api.md) and the LuaLS meta file
# (runtime/meta/paw.lua), when their sources changed since paw made them.
#
#   tools/apidoc.sh             builds paw first when the checkout has none
#   tools/apidoc.sh --if-built  does nothing when no paw of this checkout is built
#   tools/apidoc.sh regen       writes the kept files: the declarations of runtime/types, the
#                               records of the schema, the kernel's events, the schema of paw-mcp
#                               and the lowered counts of any-allowed.txt. Use it after you add a
#                               schema type, a paw.api function or area, or a Teal module. It
#                               needs no hand edit of a generated file first: it builds paw and
#                               compiles the runtime with PAW_TEAL_STALE_DECLARATIONS set, so
#                               that a declaration that is out of date is a warning and not an
#                               error, and then it runs tools/apidoc.lua. The next build and
#                               `tools/apidoc.lua check` are strict again.
#
# The dev shell runs it with --if-built, so that entering it never builds
# and says nothing.
ROOT=$(cd "$(dirname "$0")/.." && pwd)
if [ "${1:-}" = regen ]; then
  . "$ROOT/tests/tools/env.sh"
  cd "$ROOT" || exit 1
  export PAW_TEAL_STALE_DECLARATIONS=1
  want=$("$ROOT/tools/stamp.sh" "$ROOT" | sed -n 's/^rust //p')
  if ! paw_found "$want"; then
    BIN=$ROOT/target/$PROFILE_DIR
    cargo build -q --profile "${PAW_TEST_PROFILE:-dev}" -p paw-tui -p paw-mcp -p chain-lsp || exit 1
  fi
  runtime=$ROOT/target/regen-dev-runtime
  tools/dev-runtime.sh "$runtime" > /dev/null || exit 1
  PAW_RUNTIME=$runtime PAW_TEST_UNDER_RUN=1 "$BIN/paw" --clean --no-plugins -l tools/apidoc.lua
  exit $?
fi
. "$ROOT/tests/tools/env.sh"
if [ "${1:-}" = --if-built ]; then
  paw_found "$("$ROOT/tools/stamp.sh" "$ROOT" | sed -n 's/^rust //p')" || exit 0
  paw_ready > /dev/null 2>&1
  exit 0
fi
paw_ready

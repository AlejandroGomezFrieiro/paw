#!/bin/sh
# Makes the files of tools/apidoc.lua that git does not keep, the API
# reference (docs/reference/api.md) and the LuaLS meta file
# (runtime/meta/paw.lua), when their sources changed since paw made them.
#
#   tools/apidoc.sh             builds paw first when the checkout has none
#   tools/apidoc.sh --if-built  does nothing when no paw of this checkout is built
#
# The dev shell runs it with --if-built, so that entering it never builds
# and says nothing.
ROOT=$(cd "$(dirname "$0")/.." && pwd)
. "$ROOT/tests/tools/env.sh"
if [ "${1:-}" = --if-built ]; then
  paw_found "$("$ROOT/tools/stamp.sh" "$ROOT" | sed -n 's/^rust //p')" || exit 0
  paw_ready > /dev/null 2>&1
  exit 0
fi
paw_ready
